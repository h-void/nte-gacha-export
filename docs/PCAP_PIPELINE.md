# Offline PCAP / PCAPNG Decoding Pipeline (`crates/nte-pcap`)

## 1. Zero-Driver Offline Capture Workflow

The application never opens network sockets or installs packet-capture drivers. Users record a capture externally using OS-native or network tools and feed the resulting `.pcapng` or `.pcap` file into `nte-pcap` offline:

- **Windows (Zero Third-Party Driver via built-in `pktmon`)**:
  ```powershell
  pktmon filter remove
  pktmon filter add -t UDP
  pktmon start --capture --pkt-size 0 -f nte.etl
  # Flip through gacha history pages in NTE, then stop:
  pktmon stop
  pktmon etl2pcap nte.etl -o nte.pcapng
  ```
- **macOS / Linux / Router**:
  ```bash
  tcpdump -i any udp -w nte.pcapng
  ```

## 2. Pure-Rust Container & Network Demuxing (`container.rs`)

- **Container Formats**:
  - Legacy `.pcap` (microsecond & nanosecond, little-endian & big-endian)
  - `.pcapng` (SHB endianness detection, multi-interface IDB link types, EPB/SPB packets, graceful skipping of Windows `pktmon` custom metadata blocks)
- **Link Layers**: Ethernet (`1`, including 802.1Q / QinQ VLAN tags), Raw IP (`101`, `228`, `229`), Null/Loopback (`0`, `108`), Linux SLL (`113`), Linux SLL2 (`276`).
- **IP & Transport**: IPv4 with full fragment reassembly (for multi-MTU coalesced UDP responses) + IPv6 extension header walking -> UDP datagrams & TCP segments.

## 3. Clean-Room NTE Wire Decoding (`wire.rs` & `decoder.rs`)

- **Bit-Alignment Recovery**: Tests all 8 LSB bit offsets (`0..=7`) per inbound UDP datagram to handle non-byte-aligned UE5 network replication streams.
- **Request-to-Pool Correlation**:
  - Monopoly (`0x107c`, selector `4` = `Lottery_Permanent`, selector `8` = `Lottery_LimitedCharacter`, cursor = `page * 4`)
  - Arc Research (`0x080c`, cursor step `2` = `Arc_MiracleBox`)
  - Mystery Box (`0x080c` at +26, kind `0x083e` at +35, cursor at +31 step `2` = `Gashapon_MysteryBox`)
- **Record Decoding & Validation**:
  - Recognizes structured UE5 blocks (`FMonopolyLotteryRecordData`, `FForkLotteryRecordData`, `FGashaponLotteryRecordData`) and bit-aligned record streams.
  - Validates whole-second `.NET` / UE5 `FDateTime` timestamps within the valid NTE UTC range (`2024..=2036`) and resolves UE5 `FString` reward IDs case-insensitively via `DictPack::lookup_item_ci`.
  - Distinguishes normal Monopoly dice rolls (`1..=6`) from non-pull rows (`PointsGift` / `ChaseReward`).
- **Page Anchoring & Privacy**:
  - Anchors each pool to the continuous page run starting at page 1 (emits `DID_NOT_START_AT_PAGE_1` warning if page 1 was missed) and deduplicates UDP retransmissions.
  - Generates `nte-history-export` v1 compatible deterministic 32-hex-char UIDs (`SHA-256("nte|{system}|{pool_group_id}|{timestamp_raw}|{ordinal}")`).
  - Never persists or exports raw packet bytes, IP addresses, or session tokens.
