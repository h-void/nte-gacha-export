# Architecture

## Design Principles

1. **Zero Ban Risk (Strictly Offline)**: The desktop application never runs live packet capture, never installs or loads kernel drivers (`Npcap` / `WinDivert`), never touches the game process or memory, and never automates inputs. It only reads user-supplied offline `.pcapng` / `.pcap` capture files or exported JSON files from disk.
2. **Zero OCR Complexity**: Decoding canonical item IDs directly from offline captures or structured JSON eliminates multi-language OCR models, font/script truncation (Simplified vs Traditional Chinese, Japanese, Korean, Cyrillic), 16:9 crop drift, and manual low-confidence review.
3. **Pure-Rust Core + Tauri v2 Shell**: All business logic — including `.pcap` / `.pcapng` container parsing and UE5 payload decoding — lives in headless, pure-Rust crates under `crates/` with zero `libpcap` or WebKit dependencies.
4. **Cross-Language Canonical Identity**: Every item resolves case-insensitively to its canonical `item_id` from `dict-pack/core.json`, allowing instant UI display and export in all 9 official NTE locales (`zh-Hans`, `zh-Hant`, `en`, `ja`, `ko`, `de`, `es`, `fr`, `ru`).

## Workspace Layout

```text
crates/
  nte-core/    # Data model, NTE rules engine, deduplication & incremental merge, statistics
  nte-dict/    # Embedded & hot-updatable 9-locale dictionary loader, CI item lookup, localized maps
  nte-pcap/    # Pure-Rust offline .pcap/.pcapng container parser + clean-room NTE UDP decoder
  nte-store/   # Multi-profile atomic JSON persistence + rolling pre-write backups
  nte-export/  # Native JSON, community JSON importers (v1 & v2.1), Excel (.xlsx), CSV
src-tauri/     # Tauri v2 desktop shell & IPC commands
src/           # React 19 + TS + Tailwind v4 + Zustand + ECharts + TanStack + react-i18next
dict-pack/     # Baseline 9-locale official dictionary bundle + SHA-256 manifest
tools/         # sync-dict script (Waifus-Grace/NTE_Assets -> dict-pack/)
```

## Data Flow

1. **Offline `.pcapng` / `.pcap` Import**: User captures traffic externally (e.g., Windows built-in `pktmon`, Wireshark, or router `tcpdump`) and selects the file in `ImportPage`. `nte-pcap` parses the capture container in pure Rust, reassembles fragmented IPv4 UDP packets, tests all 8 LSB bit alignments, anchors continuous pages, and outputs canonical `GachaRecord`s.
2. **External JSON Import**: `nte-export` auto-detects and normalizes `nte-gacha-record v1.0`, `nte-history-export v1` (StarDB / `nte-exporter`), and `nte-gacha-export v2.1` (`NTE_Gacha_Exporter`).
3. **Incremental Merge & Persistence**: `nte-core` merges incoming records by `(pool_group, obtained_at)` semantic multiset while strictly preserving aged-out records (>180 days / >200 Mystery Box entries). `nte-store` snapshots a rolling backup before atomic write.
4. **Localized Analytics & Export**: `nte-dict` provides dynamic 9-locale item display maps for Dashboard, virtualized History table, Excel (`.xlsx`), and CSV exports.
5. **Zero-Release Dictionary Hot-Updates & Automatic Backfill**: On startup, `DictPack::load_best` prefers a SHA-256 verified hot-updated pack in `app_data_dir/dict-pack` over the bundled baseline whenever its `pack_version` is newer. Users can update online (from a configurable mirror/URL) or import an offline pack folder in `SettingsPage`; any previously imported new-patch records with `unknown` category/rarity are automatically backfilled across all profiles without changing `record_id`s.
