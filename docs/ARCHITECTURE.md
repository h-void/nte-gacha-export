# Architecture

## Design Principles

1. **Zero Ban Risk**: Completely offline processing. No memory reading, no DLL injection, no kernel drivers (`WinDivert` / `Npcap` / `pktmon`), no packet interception, and no foreground input automation (`SendInput`).
2. **Pure-Rust Core + Tauri v2 Shell**: All business logic lives in headless, independently testable workspace crates under `crates/`. `src-tauri` is a thin IPC shell so CI and developers can test core logic without WebKit/GTK dependencies.
3. **Cross-Language Canonical Identity**: Every game item resolves to a locale-independent `item_id` (derived from `NTE_Assets`). Switching game languages never fragments account history.
4. **Decoupled Dictionary Updates**: Game banner and item metadata ship as a lightweight versioned `dict-pack/` covering all 9 official NTE locales (`zh-Hans`, `zh-Hant`, `en`, `ja`, `ko`, `de`, `es`, `fr`, `ru`) with automatic OCR language & pool detection, updated independently from desktop binary releases.

## Workspace Layout

```text
crates/
  nte-core/    # Data model, NTE rules engine, deduplication & incremental merge, statistics
  nte-dict/    # Embedded & hot-updatable 9-locale dictionary loader, auto locale/pool detector, fuzzy OCR matcher
  nte-ocr/     # Layout presets, dice-pip icon detector, HSV rarity classifier, OCR backend trait
  nte-store/   # Multi-profile atomic JSON persistence + rolling pre-write backups
  nte-export/  # Native JSON, community JSON importers (v1 & v2.1), Excel (.xlsx), CSV
src-tauri/     # Tauri v2 shell, IPC commands, tauri-specta binding generation
src/           # React 19 + TS + Tailwind v4 + shadcn/ui + Zustand + ECharts + TanStack + react-i18next
dict-pack/     # Baseline 9-locale dictionary bundle + SHA-256 manifest
tools/         # sync-dict script (Waifus-Grace/NTE_Assets -> dict-pack/)
```

## Data Flow

1. **Screen Recordings (MP4/MOV/WebM)**: Decoded natively in WebView `<video>` + `<canvas>` (zero bundled `ffmpeg`), filtered for stable page frames, sent to `nte-ocr`.
2. **Screenshots (PNG/JPG/WebP)**: Sent directly to `nte-ocr`.
3. **Recognition & Normalization**: `nte-ocr` extracts per-row dice pips / bonus labels, HSV rarity, raw names, and normalized timestamps; `nte-dict` matches raw names to canonical `item_id`s within pool & rarity candidates.
4. **Human-in-the-Loop Review**: Any low-confidence row, unknown item, rarity conflict, or missing-row anomaly is surfaced in `ReviewPage` alongside the cropped source slice.
5. **Merge & Persistence**: Confirmed rows flow into `nte-core` for cross-batch incremental merging and into `nte-store` with automatic rolling snapshots before overwriting.
