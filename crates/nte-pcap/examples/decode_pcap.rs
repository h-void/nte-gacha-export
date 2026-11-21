use std::path::PathBuf;

use nte_dict::DictPack;
use nte_pcap::decode_capture_file;

fn main() {
    let Some(path_arg) = std::env::args().nth(1) else {
        eprintln!("Usage: cargo run -p nte-pcap --example decode_pcap -- <capture.pcapng>");
        std::process::exit(2);
    };
    let dict = DictPack::load_bundled().expect("failed to load bundled dictionary");
    let res = decode_capture_file(&PathBuf::from(path_arg), &dict)
        .expect("failed to decode capture file");

    println!(
        "format={} total_packets={} udp={} tcp={} reassembled_ipv4={} warnings={:?}",
        res.capture_format.as_str(),
        res.total_packets,
        res.udp_datagrams,
        res.tcp_segments,
        res.reassembled_ipv4_fragments,
        res.warnings
    );
    for (pool, rows) in &res.pools {
        println!("pool={:?} records={}", pool, rows.len());
        if let Some(first) = rows.first() {
            println!(
                "  first: uid={} item={}({}) qty={} roll={:?}/{:?} pull={} banner={:?} time={}",
                first.record_id,
                first.item_id,
                dict.display_name("zh-Hans", &first.item_id),
                first.quantity,
                first.roll_type,
                first.roll_points,
                first.counts_as_pull,
                first.banner_id,
                first.obtained_at
            );
        }
    }
}
