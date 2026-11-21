# NTE Gacha Export

[简体中文](../README.md) | English

A **zero-ban-risk**, offline-first gacha pull statistics and export desktop application for **Neverness to Everness (NTE / 异环)** built with **Tauri v2 + Rust 2024 + React 19 + Vite 8 (Rolldown) + Tailwind CSS v4 + TypeScript 7 (`tsgo`) + Oxc + ECharts 6**.

> [!IMPORTANT]
> **Zero Ban Risk Offline Architecture**
> This application **never runs live packet capture, never installs kernel drivers (no `Npcap` / `WinDivert`), never injects into the game process, never reads memory, and never automates inputs** — and requires zero OCR models.
> Capture a standard `.pcapng` / `.pcap` file externally (using Windows built-in `pktmon`, Wireshark, or a router), close the game if you prefer, and decode it offline here — or import existing community JSON exports directly.

## Key Features

- **Pure-Rust Offline `.pcapng` / `.pcap` Decoder (Zero OCR, Zero Native Capture Drivers)**:
  - Parses both legacy `.pcap` (LE/BE, us/ns) and `.pcapng` (including Windows `pktmon etl2pcap` output, multi-interface IDBs, and custom blocks) in 100% safe Rust
  - Handles Ethernet / VLAN / Raw IP / Loopback / SLL / IPv4 fragment reassembly / IPv6 and tests all 8 LSB bit alignments for UE5 UDP responses
  - Restores exact canonical `item_id`s, timestamps, and dice points across all servers and all 9 official languages
- **External JSON Import Compatibility**:
  - Read-only import for native `nte-gacha-record v1.0`, `nte-history-export v1` (StarDB / `Golumpa/nte-exporter`), and `nte-gacha-export v2.1` (`Anong0u0/NTE_Gacha_Exporter`)
- **All 9 Official NTE Locales & Official Avatar Caching**:
  - Aligned with official `NTE_Assets` (`zh-Hans`, `zh-Hant`, `en`, `ja`, `ko`, `de`, `es`, `fr`, `ru`; `zh-CN` normalized to `zh-Hans`)
  - UI defaults to OS language (`auto`) with quick header switchers for all 9 locales and dark/light themes; switching languages dynamically translates every stored pull record via canonical `item_id`
  - Dynamically fetches & caches official 256×256 character portraits and Arc icons using verified paths in `dict-pack/core.json` (magic-byte validation + zero bundled game art in the repo)
- **NTE-Native Rules Engine & Dual Visualizations**:
  - **Limited Board**: 90 hard pity (no 50/50 — guaranteed rate-up S-Class), excludes non-pull `Points Gift` / `Slumberland` / `Chase Reward` rows
  - **Standard Board**: 90 hard pity & pull stats
  - **Arc Research**: 60 S-Class pity / 80 featured UP hard pity, 25/75 win-rate & guarantee tracking
  - **Mystery Box**: 15-draw finite event pool preservation (beyond the in-game 200-record / 6-month limits)
  - ECharts 6 rarity donut + S-Class pity distribution bar chart, S-Class portrait timeline, and virtual-scrolled history table
- **Safe Multi-Profile Storage & Exports**: Atomic JSON persistence with rolling pre-write backups (up to 20); export to JSON, multi-sheet Excel (`.xlsx`), and CSV.

## Documentation

- [Architecture](./ARCHITECTURE.md)
- [Offline PCAP Decoding Pipeline](./PCAP_PIPELINE.md)
- [Data Schema & Deduplication](./DATA_SCHEMA.md)

## Development

```bash
pnpm install
pnpm check:all
pnpm tauri:dev

# Refresh 9-locale official dictionary pack & icon paths from Waifus-Grace/NTE_Assets
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack
```

## Acknowledgements

All core Rust crates (offline `.pcap`/`.pcapng` & UE5 decoder, rules engine, storage, exporters), Tauri v2 shell, and React 19 UI are clean-room implementations; upstream game tables, banner rules, and import interoperability were informed by:

- [Waifus-Grace/NTE_Assets](https://github.com/Waifus-Grace/NTE_Assets) — Game DataTables, official 9-locale localization text, and official 256×256 character & Arc icon paths
- [Anong0u0/NTE_Gacha_Exporter](https://github.com/Anong0u0/NTE_Gacha_Exporter) (`MIT License`) — NTE banner rules, UE5 UDP payload structure verification, and `nte-gacha-export v2.1` JSON import compatibility
- [StarDB](https://stardb.gg) / `Golumpa/nte-exporter` — `nte-history-export v1` read-only JSON import compatibility and UID convention
- [h-void/wuwa-gacha-export](https://github.com/h-void/wuwa-gacha-export) — Shared Tauri v2 + Rust 2024 + Vite 8 + TypeScript 7 + Oxc + ECharts 6 desktop architecture

## Disclaimer

- This is an independent, fan-made open-source tool and is not affiliated with, endorsed by, or sponsored by **Hotta Studio** or **Perfect World Games**.
- *Neverness to Everness (NTE)* and all related character/Arc names, trademarks, and dynamically cached official portraits are the property of their respective owners. This repository bundles zero game art assets; official portraits are cached locally at runtime solely for personal pull visualization.
- Strictly offline, zero-ban-risk architecture: zero live packet capture, zero kernel drivers (`Npcap` / `WinDivert`), zero process injection, zero memory reading, and zero input automation.

## License

[MIT](../LICENSE)
