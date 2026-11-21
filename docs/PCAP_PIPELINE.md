# Offline PCAP / PCAPNG Decoding Pipeline (`crates/nte-pcap`)

## 1. Zero-Driver Offline Capture Workflow

The application never opens network sockets or installs packet-capture drivers. Users record a capture externally using OS-native or network tools and feed the resulting `.pcapng` or `.pcap` file into `nte-pcap` offline:

- **Windows (Zero Third-Party Driver via built-in `pktmon`)**:
  ```powershell
  # Log into the game first so the capture contains only gacha UDP traffic
  pktmon filter remove
  pktmon filter add -t UDP
  pktmon start --capture --comp nics --pkt-size 0 -f nte.etl
  # Flip through gacha history pages in NTE, then stop:
  pktmon stop
  pktmon etl2pcap nte.etl --out nte.pcapng
  pktmon filter remove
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
- **Stack-Layer Deduplication**: Automatically deduplicates back-to-back identical datagrams captured across multiple Windows networking stack layers (e.g. `pktmon` without `--comp nics`).

## 3. Verified Clean-Room UE5 Wire Decoding (`wire.rs` & `decoder.rs`)

- **Bit-Alignment Recovery**: Unreal Engine 5 `FBitWriter` packs RPC records at arbitrary LSB bit offsets (`0..=7`). Testing all 8 right-shift alignments recovers plain byte-aligned UE5 `FArchive` fields uniformly (Monopoly default shift `2`, Arc default shift `1`, bit-packed responses e.g. shift `7`).
- **Request-to-Pool Correlation**:
  - **Mystery Box** (`>= 54` bytes): `0x080C` at `+26`, cursor (`page * 2`) at `+31`, kind `0x083E` at `+35` -> `Gashapon_MysteryBox`.
  - **Monopoly** (`>= 45` bytes): cursor (`page * 4`) at `+31`, `0x107C` at `+35`, selector (`4` = `Lottery_Permanent`, `8` = `Lottery_LimitedCharacter`) at `+40`.
  - **Arc Research** (`>= 34` bytes): `0x080C` at `+24`, cursor (`page * 2`) at `+29` -> `Arc_MiracleBox`.
- **Verified UE5 Record Layouts (after LSB bit alignment)**:
  - **Monopoly (`FMonopolyLotteryRecordData`)**:
    `roll: i32` (`-1` = ChaseReward, `0` = PointsGift, `1..=6` = Dice) + `reward_with_qty: FString` (e.g. `"Dice_ticket_02,50"` or `"1033"`) + `secondary: FString` + `items: TArray<FString>` + `pool_id: FString` (`CardPool_Character` / `CardPool_NewRole`) + `dotnet_ticks: u64`.
  - **Arc Research (`FForkLotteryRecordData`)**:
    `reward_id: FString` + `pool_id: FString` (`ForkLottery_*`, preserved as `banner_id`) + `dotnet_ticks: u64`.
  - **Mystery Box (`FGashaponLotteryRecordData`)**:
    Structured block carrying `reward_id`, exact `quantity`, record flag, and `.NET FDateTime` ticks.
- **Coalesced Multi-Page Responses & Anchoring**:
  - Multi-page responses (e.g. 10 records = two 5-record pages with an internal `FMonopolyLotteryRecordData` header) are automatically split into 5-row page chunks to keep pipelined page pairing aligned.
  - Anchors each pool to the continuous page run starting at page 1 (emits `DID_NOT_START_AT_PAGE_1` if page 1 is missing) and deduplicates retransmissions.
  - Generates `nte-history-export` v1 / StarDB compatible 32-hex-char deterministic UIDs (`SHA-256("nte|{system}|{pool_group_id}|{raw_shifted_ticks_le_hex}|{ordinal}")`).
  - Never persists or exports raw packet bytes, IP addresses, or session tokens.
