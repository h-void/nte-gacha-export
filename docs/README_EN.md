# NTE Gacha Export

[简体中文](../README.md) | English

A **zero-ban-risk**, offline-first gacha pull statistics and export desktop application for **Neverness to Everness (NTE / 异环)** built with **Tauri v2 + Rust + React 19**.

> [!IMPORTANT]
> **Zero Ban Risk Guarantee**
> This tool runs **100% offline**. It never injects into the game process, never reads memory, never loads kernel drivers (no `WinDivert`, `Npcap`, or `pktmon`), never intercepts network packets, and never automates mouse/keyboard inputs. Record or screenshot your in-game pull history manually with built-in OS/GPU/console/mobile tools, close the game if you prefer, and drag the media into this app.

## Key Features

- **Zero-Intrusion Imports**:
  - Drag-and-drop screen recordings (native WebView hardware decoding + automatic keyframe deduplication, zero bundled `ffmpeg`)
  - Batch screenshot import (adaptive table cropping + connected-component dice-pip icon counter + HSV rarity verification)
  - Read-only migration import from community JSON formats (`nte-history-export v1`, `nte-gacha-export v2.1`) and native `nte-gacha-record v1.0`
- **All 9 Official NTE Locales with Auto-Detection**: Matches all 9 official `NTE_Assets` languages (`zh-Hans`, `zh-Hant`, `en`, `ja`, `ko`, `de`, `es`, `fr`, `ru`, with `zh-CN` normalized to `zh-Hans`). UI defaults to auto-following the OS language, and screenshot/video imports automatically detect both game language and pool group under canonical `item_id`s.
- **NTE-Native Rules Engine**:
  - **Limited Board**: 90 hard pity (no 50/50 — guaranteed rate-up S-Class), excludes non-pull `Points Gift` / `Slumberland` rows, supports banner/rerun segmentation
  - **Standard Board**: 90 hard pity & pull stats
  - **Arc Research**: 60 S-Class pity / 80 featured UP hard pity, 25/75 win-rate & guarantee tracking
  - **Mystery Box**: 15-draw finite event pool preservation (beyond the in-game 200-record / 6-month limits)
- **Low-Confidence Review Workbench**: Side-by-side image crop inspection and dictionary autocomplete before committing uncertain OCR rows.
- **Safe Multi-Profile Storage & Exports**: Atomic JSON persistence with rolling pre-write backups; export to JSON, multi-sheet Excel (`.xlsx`), CSV, and shareable summary PNG cards.

## Documentation

- [Architecture](./ARCHITECTURE.md)
- [Data Schema & Deduplication](./DATA_SCHEMA.md)
- [Offline OCR Pipeline](./OCR_PIPELINE.md)

## Development

```bash
pnpm install
pnpm typecheck && pnpm test && pnpm build
cargo test
pnpm tauri dev

# Refresh 10-locale dictionary pack from Waifus-Grace/NTE_Assets
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack
```

## License

[MIT](../LICENSE)
