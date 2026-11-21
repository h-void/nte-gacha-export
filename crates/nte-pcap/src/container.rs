use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureFormat {
    Pcap,
    PcapNg,
}

impl CaptureFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pcap => "pcap",
            Self::PcapNg => "pcapng",
        }
    }
}

#[derive(Debug, Error)]
pub enum ContainerError {
    #[error("file is too short to be a valid .pcap or .pcapng capture")]
    TooShort,
    #[error("unrecognized capture magic header (expected .pcap or .pcapng)")]
    UnknownMagic,
    #[error("corrupted {format} block at byte offset {offset}")]
    CorruptedBlock { format: &'static str, offset: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpDatagram {
    pub packet_index: usize,
    pub src: SocketAddr,
    pub dst: SocketAddr,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpSegment {
    pub packet_index: usize,
    pub src: SocketAddr,
    pub dst: SocketAddr,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ParsedCapture {
    pub format: CaptureFormat,
    pub total_packets: usize,
    pub udp_datagrams: Vec<UdpDatagram>,
    pub tcp_segments: Vec<TcpSegment>,
    pub reassembled_ipv4_fragments: usize,
}

const LINKTYPE_NULL: u32 = 0;
const LINKTYPE_ETHERNET: u32 = 1;
const LINKTYPE_RAW: u32 = 101;
const LINKTYPE_LOOP: u32 = 108;
const LINKTYPE_LINUX_SLL: u32 = 113;
const LINKTYPE_IPV4: u32 = 228;
const LINKTYPE_IPV6: u32 = 229;
const LINKTYPE_LINUX_SLL2: u32 = 276;

/// Parses a `.pcap` or `.pcapng` capture buffer entirely in pure Rust (no libpcap/Npcap required).
pub fn parse_capture_bytes(bytes: &[u8]) -> Result<ParsedCapture, ContainerError> {
    if bytes.len() < 12 {
        return Err(ContainerError::TooShort);
    }

    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    match magic {
        0x0A0D_0D0A => parse_pcapng(bytes),
        0xA1B2_C3D4 | 0xD4C3_B2A1 | 0xA1B2_3C4D | 0x4D3C_B2A1 => parse_legacy_pcap(bytes, magic),
        _ => Err(ContainerError::UnknownMagic),
    }
}

#[derive(Debug, Hash, PartialEq, Eq)]
struct FragKey {
    src: Ipv4Addr,
    dst: Ipv4Addr,
    ident: u16,
    proto: u8,
}

#[derive(Debug, Default)]
struct FragBucket {
    chunks: Vec<(usize, Vec<u8>)>,
    total_len: Option<usize>,
}

struct DemuxState {
    total_packets: usize,
    udp_datagrams: Vec<UdpDatagram>,
    tcp_segments: Vec<TcpSegment>,
    reassembled_ipv4_fragments: usize,
    ipv4_frags: HashMap<FragKey, FragBucket>,
}

impl DemuxState {
    fn new() -> Self {
        Self {
            total_packets: 0,
            udp_datagrams: Vec::new(),
            tcp_segments: Vec::new(),
            reassembled_ipv4_fragments: 0,
            ipv4_frags: HashMap::new(),
        }
    }

    fn ingest_frame(&mut self, link_type: u32, frame: &[u8]) {
        let packet_index = self.total_packets;
        self.total_packets += 1;

        match link_type {
            LINKTYPE_ETHERNET => self.demux_ethernet(packet_index, frame),
            LINKTYPE_RAW => self.demux_raw_ip(packet_index, frame),
            LINKTYPE_IPV4 => self.demux_ipv4(packet_index, frame),
            LINKTYPE_IPV6 => self.demux_ipv6(packet_index, frame),
            LINKTYPE_NULL | LINKTYPE_LOOP => {
                if frame.len() > 4 {
                    self.demux_raw_ip(packet_index, &frame[4..]);
                }
            }
            LINKTYPE_LINUX_SLL => {
                if frame.len() >= 16 {
                    let proto = u16::from_be_bytes([frame[14], frame[15]]);
                    self.demux_ethertype(packet_index, proto, &frame[16..]);
                }
            }
            LINKTYPE_LINUX_SLL2 => {
                if frame.len() >= 20 {
                    let proto = u16::from_be_bytes([frame[0], frame[1]]);
                    self.demux_ethertype(packet_index, proto, &frame[20..]);
                }
            }
            _ => {
                // Fallback: try raw IP inspection if frame starts with IPv4/IPv6 header.
                self.demux_raw_ip(packet_index, frame);
            }
        }
    }

    fn demux_ethernet(&mut self, packet_index: usize, frame: &[u8]) {
        if frame.len() < 14 {
            return;
        }
        let mut offset = 12usize;
        let mut ethertype = u16::from_be_bytes([frame[offset], frame[offset + 1]]);
        offset += 2;

        // Peel up to 2 802.1Q / 802.1ad VLAN tags.
        for _ in 0..2 {
            if matches!(ethertype, 0x8100 | 0x88A8 | 0x9100) && frame.len() >= offset + 4 {
                ethertype = u16::from_be_bytes([frame[offset + 2], frame[offset + 3]]);
                offset += 4;
            } else {
                break;
            }
        }
        self.demux_ethertype(packet_index, ethertype, &frame[offset..]);
    }

    fn demux_ethertype(&mut self, packet_index: usize, ethertype: u16, payload: &[u8]) {
        match ethertype {
            0x0800 => self.demux_ipv4(packet_index, payload),
            0x86DD => self.demux_ipv6(packet_index, payload),
            _ => {}
        }
    }

    fn demux_raw_ip(&mut self, packet_index: usize, payload: &[u8]) {
        let Some(&first) = payload.first() else {
            return;
        };
        match first >> 4 {
            4 => self.demux_ipv4(packet_index, payload),
            6 => self.demux_ipv6(packet_index, payload),
            _ => {}
        }
    }

    fn demux_ipv4(&mut self, packet_index: usize, pkt: &[u8]) {
        if pkt.len() < 20 || (pkt[0] >> 4) != 4 {
            return;
        }
        let ihl = usize::from(pkt[0] & 0x0F) * 4;
        if ihl < 20 || pkt.len() < ihl {
            return;
        }
        let total_len = usize::from(u16::from_be_bytes([pkt[2], pkt[3]]));
        let end = if total_len >= ihl && total_len <= pkt.len() {
            total_len
        } else {
            pkt.len()
        };

        let ident = u16::from_be_bytes([pkt[4], pkt[5]]);
        let flags_frag = u16::from_be_bytes([pkt[6], pkt[7]]);
        let more_frags = (flags_frag & 0x2000) != 0;
        let frag_offset = usize::from(flags_frag & 0x1FFF) * 8;
        let proto = pkt[9];
        let src = Ipv4Addr::new(pkt[12], pkt[13], pkt[14], pkt[15]);
        let dst = Ipv4Addr::new(pkt[16], pkt[17], pkt[18], pkt[19]);
        let l4 = &pkt[ihl..end];

        if !more_frags && frag_offset == 0 {
            self.demux_transport(packet_index, IpAddr::V4(src), IpAddr::V4(dst), proto, l4);
            return;
        }

        // Reassemble fragmented IPv4 packets (handles coalesced multi-page UDP responses).
        let key = FragKey {
            src,
            dst,
            ident,
            proto,
        };
        let bucket = self.ipv4_frags.entry(key).or_default();
        if !more_frags {
            bucket.total_len = Some(frag_offset + l4.len());
        }
        bucket.chunks.push((frag_offset, l4.to_vec()));

        if let Some(expected_len) = bucket.total_len
            && let Some(reassembled) = try_reassemble(&bucket.chunks, expected_len)
        {
            self.ipv4_frags.remove(&FragKey {
                src,
                dst,
                ident,
                proto,
            });
            self.reassembled_ipv4_fragments += 1;
            self.demux_transport(
                packet_index,
                IpAddr::V4(src),
                IpAddr::V4(dst),
                proto,
                &reassembled,
            );
        }
    }

    fn demux_ipv6(&mut self, packet_index: usize, pkt: &[u8]) {
        if pkt.len() < 40 || (pkt[0] >> 4) != 6 {
            return;
        }
        let payload_len = usize::from(u16::from_be_bytes([pkt[4], pkt[5]]));
        let mut next_hdr = pkt[6];
        let mut src_bytes = [0u8; 16];
        let mut dst_bytes = [0u8; 16];
        src_bytes.copy_from_slice(&pkt[8..24]);
        dst_bytes.copy_from_slice(&pkt[24..40]);
        let src = IpAddr::V6(Ipv6Addr::from(src_bytes));
        let dst = IpAddr::V6(Ipv6Addr::from(dst_bytes));

        let end = (40 + payload_len).min(pkt.len());
        let mut offset = 40usize;

        // Walk standard IPv6 extension headers if present.
        for _ in 0..8 {
            match next_hdr {
                0 | 43 | 60 => {
                    if offset + 2 > end {
                        return;
                    }
                    let ext_next = pkt[offset];
                    let ext_len = (usize::from(pkt[offset + 1]) + 1) * 8;
                    if offset + ext_len > end {
                        return;
                    }
                    next_hdr = ext_next;
                    offset += ext_len;
                }
                44 => {
                    if offset + 8 > end {
                        return;
                    }
                    next_hdr = pkt[offset];
                    offset += 8;
                }
                _ => break,
            }
        }

        if offset <= end {
            self.demux_transport(packet_index, src, dst, next_hdr, &pkt[offset..end]);
        }
    }

    fn demux_transport(
        &mut self,
        packet_index: usize,
        src_ip: IpAddr,
        dst_ip: IpAddr,
        proto: u8,
        l4: &[u8],
    ) {
        match proto {
            17 => {
                // UDP
                if l4.len() < 8 {
                    return;
                }
                let src_port = u16::from_be_bytes([l4[0], l4[1]]);
                let dst_port = u16::from_be_bytes([l4[2], l4[3]]);
                let udp_len = usize::from(u16::from_be_bytes([l4[4], l4[5]]));
                let end = if udp_len >= 8 && udp_len <= l4.len() {
                    udp_len
                } else {
                    l4.len()
                };
                if end > 8 {
                    self.udp_datagrams.push(UdpDatagram {
                        packet_index,
                        src: SocketAddr::new(src_ip, src_port),
                        dst: SocketAddr::new(dst_ip, dst_port),
                        payload: l4[8..end].to_vec(),
                    });
                }
            }
            6 => {
                // TCP
                if l4.len() < 20 {
                    return;
                }
                let src_port = u16::from_be_bytes([l4[0], l4[1]]);
                let dst_port = u16::from_be_bytes([l4[2], l4[3]]);
                let data_offset = usize::from(l4[12] >> 4) * 4;
                if data_offset >= 20 && data_offset < l4.len() {
                    self.tcp_segments.push(TcpSegment {
                        packet_index,
                        src: SocketAddr::new(src_ip, src_port),
                        dst: SocketAddr::new(dst_ip, dst_port),
                        payload: l4[data_offset..].to_vec(),
                    });
                }
            }
            _ => {}
        }
    }
}

fn try_reassemble(chunks: &[(usize, Vec<u8>)], expected_len: usize) -> Option<Vec<u8>> {
    if expected_len == 0 || expected_len > 65_535 {
        return None;
    }
    let mut covered = vec![false; expected_len];
    let mut out = vec![0u8; expected_len];
    for (offset, data) in chunks {
        let end = offset.saturating_add(data.len()).min(expected_len);
        if *offset >= end {
            continue;
        }
        let slice_len = end - *offset;
        out[*offset..end].copy_from_slice(&data[..slice_len]);
        for flag in &mut covered[*offset..end] {
            *flag = true;
        }
    }
    if covered.into_iter().all(|b| b) {
        Some(out)
    } else {
        None
    }
}

fn read_u32(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u32> {
    let slice: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    Some(if little_endian {
        u32::from_le_bytes(slice)
    } else {
        u32::from_be_bytes(slice)
    })
}

fn read_u16(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u16> {
    let slice: [u8; 2] = bytes.get(offset..offset + 2)?.try_into().ok()?;
    Some(if little_endian {
        u16::from_le_bytes(slice)
    } else {
        u16::from_be_bytes(slice)
    })
}

fn parse_legacy_pcap(bytes: &[u8], magic_le: u32) -> Result<ParsedCapture, ContainerError> {
    if bytes.len() < 24 {
        return Err(ContainerError::TooShort);
    }
    let little_endian = matches!(magic_le, 0xA1B2_C3D4 | 0xA1B2_3C4D);
    let link_type = read_u32(bytes, 20, little_endian).ok_or(ContainerError::CorruptedBlock {
        format: "pcap",
        offset: 0,
    })?;

    let mut state = DemuxState::new();
    let mut offset = 24usize;
    while offset + 16 <= bytes.len() {
        let incl_len = read_u32(bytes, offset + 8, little_endian).unwrap_or(0) as usize;
        offset += 16;
        if offset + incl_len > bytes.len() {
            break;
        }
        state.ingest_frame(link_type, &bytes[offset..offset + incl_len]);
        offset += incl_len;
    }

    Ok(ParsedCapture {
        format: CaptureFormat::Pcap,
        total_packets: state.total_packets,
        udp_datagrams: state.udp_datagrams,
        tcp_segments: state.tcp_segments,
        reassembled_ipv4_fragments: state.reassembled_ipv4_fragments,
    })
}

fn parse_pcapng(bytes: &[u8]) -> Result<ParsedCapture, ContainerError> {
    let mut state = DemuxState::new();
    let mut little_endian = true;
    let mut interfaces: Vec<u32> = Vec::new();
    let mut offset = 0usize;

    while offset + 12 <= bytes.len() {
        let raw_type_le = u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]);

        // Section Header Block (0x0A0D0D0A is palindromic, endianness determined by Byte-Order Magic at +8).
        if raw_type_le == 0x0A0D_0D0A {
            if offset + 28 > bytes.len() {
                return Err(ContainerError::CorruptedBlock {
                    format: "pcapng",
                    offset,
                });
            }
            let bom = u32::from_le_bytes([
                bytes[offset + 8],
                bytes[offset + 9],
                bytes[offset + 10],
                bytes[offset + 11],
            ]);
            little_endian = match bom {
                0x1A2B_3C4D => true,
                0x4D3C_2B1A => false,
                _ => {
                    return Err(ContainerError::CorruptedBlock {
                        format: "pcapng",
                        offset,
                    });
                }
            };
            let block_len = read_u32(bytes, offset + 4, little_endian).unwrap_or(0) as usize;
            if block_len < 28 || offset + block_len > bytes.len() {
                return Err(ContainerError::CorruptedBlock {
                    format: "pcapng",
                    offset,
                });
            }
            interfaces.clear();
            offset += block_len;
            continue;
        }

        let block_type = read_u32(bytes, offset, little_endian).unwrap_or(0);
        let block_len = read_u32(bytes, offset + 4, little_endian).unwrap_or(0) as usize;
        if block_len < 12 || offset + block_len > bytes.len() {
            break;
        }

        let body = &bytes[offset + 8..offset + block_len - 4];
        match block_type {
            0x0000_0001 => {
                // Interface Description Block (IDB)
                if let Some(link_type) = read_u16(body, 0, little_endian) {
                    interfaces.push(u32::from(link_type));
                }
            }
            0x0000_0006 => {
                // Enhanced Packet Block (EPB)
                if body.len() >= 20 {
                    let iface_id = read_u32(body, 0, little_endian).unwrap_or(0) as usize;
                    let cap_len = read_u32(body, 12, little_endian).unwrap_or(0) as usize;
                    if 20 + cap_len <= body.len() {
                        let link_type = interfaces
                            .get(iface_id)
                            .copied()
                            .unwrap_or(LINKTYPE_ETHERNET);
                        state.ingest_frame(link_type, &body[20..20 + cap_len]);
                    }
                }
            }
            0x0000_0003 => {
                // Simple Packet Block (SPB)
                if body.len() >= 4 {
                    let link_type = interfaces.first().copied().unwrap_or(LINKTYPE_ETHERNET);
                    state.ingest_frame(link_type, &body[4..]);
                }
            }
            _ => {
                // Gracefully skip NRB, ISB, pktmon custom metadata blocks, etc.
            }
        }

        offset += block_len;
    }

    Ok(ParsedCapture {
        format: CaptureFormat::PcapNg,
        total_packets: state.total_packets,
        udp_datagrams: state.udp_datagrams,
        tcp_segments: state.tcp_segments,
        reassembled_ipv4_fragments: state.reassembled_ipv4_fragments,
    })
}

/// Test helper constructors for generating valid synthetic `.pcap` and `.pcapng` byte streams.
#[cfg(test)]
pub(crate) mod test_builders {
    use super::*;

    pub fn build_eth_ipv4_udp_frame(
        src_ip: [u8; 4],
        src_port: u16,
        dst_ip: [u8; 4],
        dst_port: u16,
        payload: &[u8],
    ) -> Vec<u8> {
        let udp_len = (8 + payload.len()) as u16;
        let ip_len = 20 + udp_len;
        let mut frame = Vec::with_capacity(14 + usize::from(ip_len));
        // Ethernet header (14 bytes)
        frame.extend_from_slice(&[0u8; 12]);
        frame.extend_from_slice(&0x0800u16.to_be_bytes());
        // IPv4 header (20 bytes)
        frame.push(0x45);
        frame.push(0);
        frame.extend_from_slice(&ip_len.to_be_bytes());
        frame.extend_from_slice(&0x1234u16.to_be_bytes());
        frame.extend_from_slice(&0u16.to_be_bytes());
        frame.push(64);
        frame.push(17); // UDP
        frame.extend_from_slice(&0u16.to_be_bytes());
        frame.extend_from_slice(&src_ip);
        frame.extend_from_slice(&dst_ip);
        // UDP header (8 bytes)
        frame.extend_from_slice(&src_port.to_be_bytes());
        frame.extend_from_slice(&dst_port.to_be_bytes());
        frame.extend_from_slice(&udp_len.to_be_bytes());
        frame.extend_from_slice(&0u16.to_be_bytes());
        frame.extend_from_slice(payload);
        frame
    }

    pub fn build_legacy_pcap(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0xA1B2_C3D4u32.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&65535u32.to_le_bytes());
        out.extend_from_slice(&LINKTYPE_ETHERNET.to_le_bytes());
        for (idx, frame) in frames.iter().enumerate() {
            out.extend_from_slice(&(1_700_000_000u32 + idx as u32).to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            out.extend_from_slice(frame);
        }
        out
    }

    pub fn build_pcapng(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        // SHB (28 bytes)
        out.extend_from_slice(&0x0A0D_0D0Au32.to_le_bytes());
        out.extend_from_slice(&28u32.to_le_bytes());
        out.extend_from_slice(&0x1A2B_3C4Du32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(-1i64).to_le_bytes());
        out.extend_from_slice(&28u32.to_le_bytes());

        // IDB (20 bytes)
        out.extend_from_slice(&0x0000_0001u32.to_le_bytes());
        out.extend_from_slice(&20u32.to_le_bytes());
        out.extend_from_slice(&(LINKTYPE_ETHERNET as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&65535u32.to_le_bytes());
        out.extend_from_slice(&20u32.to_le_bytes());

        // Custom pktmon-like metadata block (16 bytes) to prove non-packet blocks are skipped cleanly.
        out.extend_from_slice(&0x0000_0BADu32.to_le_bytes());
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        out.extend_from_slice(&16u32.to_le_bytes());

        for frame in frames {
            let padded_len = (frame.len() + 3) & !3;
            let block_len = (32 + padded_len) as u32;
            out.extend_from_slice(&0x0000_0006u32.to_le_bytes());
            out.extend_from_slice(&block_len.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes()); // interface_id
            out.extend_from_slice(&0u32.to_le_bytes()); // ts_high
            out.extend_from_slice(&0u32.to_le_bytes()); // ts_low
            out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            out.extend_from_slice(frame);
            out.resize(out.len() + (padded_len - frame.len()), 0);
            out.extend_from_slice(&block_len.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_builders::*;
    use super::*;

    #[test]
    fn parses_legacy_pcap_and_pcapng_udp_datagrams() {
        let f1 = build_eth_ipv4_udp_frame([10, 0, 0, 2], 51234, [47, 1, 2, 3], 7777, b"hello-nte");
        let pcap = build_legacy_pcap(std::slice::from_ref(&f1));
        let parsed_pcap = parse_capture_bytes(&pcap).unwrap();
        assert_eq!(parsed_pcap.format, CaptureFormat::Pcap);
        assert_eq!(parsed_pcap.udp_datagrams.len(), 1);
        assert_eq!(parsed_pcap.udp_datagrams[0].payload, b"hello-nte");

        let pcapng = build_pcapng(&[f1]);
        let parsed_ng = parse_capture_bytes(&pcapng).unwrap();
        assert_eq!(parsed_ng.format, CaptureFormat::PcapNg);
        assert_eq!(parsed_ng.udp_datagrams.len(), 1);
        assert_eq!(parsed_ng.udp_datagrams[0].payload, b"hello-nte");
    }

    #[test]
    fn reassembles_fragmented_ipv4_udp_packets() {
        let payload = b"fragmented-nte-udp-payload-0123456789";
        let udp_len = (8 + payload.len()) as u16;
        let mut udp = Vec::new();
        udp.extend_from_slice(&7777u16.to_be_bytes());
        udp.extend_from_slice(&51234u16.to_be_bytes());
        udp.extend_from_slice(&udp_len.to_be_bytes());
        udp.extend_from_slice(&0u16.to_be_bytes());
        udp.extend_from_slice(payload);

        let split = 16usize; // multiple of 8 bytes
        let make_frag = |offset_bytes: usize, mf: bool, data: &[u8]| {
            let ip_len = (20 + data.len()) as u16;
            let flags_frag = ((offset_bytes / 8) as u16) | if mf { 0x2000 } else { 0 };
            let mut frame = Vec::new();
            frame.extend_from_slice(&[0u8; 12]);
            frame.extend_from_slice(&0x0800u16.to_be_bytes());
            frame.push(0x45);
            frame.push(0);
            frame.extend_from_slice(&ip_len.to_be_bytes());
            frame.extend_from_slice(&0x4242u16.to_be_bytes());
            frame.extend_from_slice(&flags_frag.to_be_bytes());
            frame.push(64);
            frame.push(17);
            frame.extend_from_slice(&0u16.to_be_bytes());
            frame.extend_from_slice(&[47, 1, 2, 3]);
            frame.extend_from_slice(&[10, 0, 0, 2]);
            frame.extend_from_slice(data);
            frame
        };

        let f1 = make_frag(0, true, &udp[..split]);
        let f2 = make_frag(split, false, &udp[split..]);
        let pcapng = build_pcapng(&[f1, f2]);
        let parsed = parse_capture_bytes(&pcapng).unwrap();
        assert_eq!(parsed.reassembled_ipv4_fragments, 1);
        assert_eq!(parsed.udp_datagrams.len(), 1);
        assert_eq!(parsed.udp_datagrams[0].payload, payload);
    }
}
