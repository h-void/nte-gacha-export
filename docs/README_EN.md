<div align="center">
  <img src="../src/assets/app-icon.png" width="96" alt="NTE Gacha Export" />
  <h1>NTE Gacha Export</h1>
  <p>Offline desktop gacha analyzer & exporter for Neverness to Everness (Windows / macOS / Linux)</p>
  <p><a href="../README.md">简体中文</a> | <strong>English</strong></p>
</div>

![Dashboard Dark Mode](./images/dashboard-dark.png)

## Highlights

- **Offline `.pcapng` / `.pcap` & JSON Import**: Pure-Rust decoder for captures recorded via Windows built-in `pktmon`, `tcpdump`, or Wireshark across all servers & 9 languages, plus StarDB and `NTE_Gacha_Exporter` JSON import.
- **NTE-Native Rules & Banner/Rerun Segmentation**: Supports Limited Board (90 pity, excludes bonus non-pull rows), Standard Board, Arc Research (60/80 pity & 25/75 win rate), and Mystery Box (preserves history past the 200-entry limit). Includes an upgraded ECharts 6 pity distribution bar chart (**bin granularity toggle, min/median/max, soft-pity line, hit-list tooltips**) and **banner/rerun phase & monthly breakdowns** powered by the official `dict-pack` schedule (supporting dual-UP phases, paired Arc `ForkLottery_*` banners, and true cross-phase carried pity).
- **Multi-Account Profiles & One-Click Backup Restore**: Header account switcher popover plus full profile creation/editing/deletion in **Settings**; rolling pre-write backups, manual snapshots, and **one-click restore** (auto-backs up current data first and can even recover deleted profiles).
- **Shareable Long-Image PNG & Multi-Format Export**: Built-in offline Canvas 2D **2x Retina share card** generator (current pool or all-pools overview, dark/light themes, UID privacy mask, Save PNG & Copy Image), plus **Excel (`.xlsx`) / JSON / CSV** export.
- **9 Official Locales & Official Portraits**: Instant language switching translates all stored history; official 256×256 character & Arc icons are cached locally on demand with SHA-256 dictionary hot-updates.

## Screenshots

| Light Mode | Shareable Long-Image Export | Multi-Account & One-Click Backup Restore |
| --- | --- | --- |
| ![Light Mode](./images/dashboard-light.png) | ![Share Card Modal](./images/share-card-modal.png) | ![Profiles & Backups](./images/settings-profiles-backups.png) |

| Pull History (Virtualized + Official Avatars) | Offline Import & Capture Guide |
| --- | --- |
| ![Pull History](./images/history-dark.png) | ![Offline Import](./images/import-dark.png) |

## Quick Start Guide

Download the installer from [GitHub Releases](https://github.com/h-void/nte-gacha-export/releases), then import your pulls:

### Option 1: Windows Built-in `pktmon` Capture (Recommended)
1. Launch *Neverness to Everness* and open the gacha screen. Open **Administrator PowerShell** and start Windows' built-in `pktmon`:
   ```powershell
   pktmon filter remove
   pktmon filter add -t UDP
   pktmon start --capture --comp nics --pkt-size 0 -f nte.etl
   ```
2. Switch to the game and flip through the history pages you want to record (Limited / Standard / Arc Research / Mystery Box).
3. Return to PowerShell to stop and convert to `.pcapng` (you may close the game first):
   ```powershell
   pktmon stop
   pktmon etl2pcap nte.etl --out nte.pcapng
   pktmon filter remove
   ```
4. Open **NTE Gacha Export → Import** and select `nte.pcapng` to decode & merge offline.

### Option 2: macOS / Linux / Router Capture
```bash
tcpdump -i any udp -w nte.pcapng
# Flip through in-game history pages, press Ctrl+C, then import nte.pcapng
```

### Option 3: Import Existing Community JSON
- Go to **Import → Choose JSON File** to import native backups, StarDB (`nte-history-export v1`), or `NTE_Gacha_Exporter v2.1`.

### Handy Tips

- **New game update / characters?** Go to **Settings → Dictionary Pack → Check & Update Online** to hot-update names & icon paths and automatically backfill previously unknown records.
- **Multi-account & backup recovery**: Use the top-right account popover to switch profiles, or visit **Settings** to create/edit/delete profiles, take manual snapshots, or restore any auto/manual/pre-delete backup in one click.
- **Export & share cards**: Click **Share Card** on the **Dashboard** to export/copy a high-DPI PNG summary (with optional UID masking), or open **History** to export **Excel (`.xlsx`) / JSON / CSV**.
- **Technical Docs**: [Architecture](./ARCHITECTURE.md) · [Offline PCAP Pipeline](./PCAP_PIPELINE.md) · [Data Schema](./DATA_SCHEMA.md)

## Development

Requires Node.js 24+, pnpm 12+, and stable Rust:

```bash
pnpm install
pnpm tauri:dev      # Desktop dev preview
pnpm check:all      # TS 7 / Oxlint / Oxfmt / Vitest 5 / Vite 8 / Rust tests
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack  # Refresh 9-locale dict & icon paths
```

## Credits & Disclaimer

- Informed by [Waifus-Grace/NTE_Assets](https://github.com/Waifus-Grace/NTE_Assets), [Anong0u0/NTE_Gacha_Exporter](https://github.com/Anong0u0/NTE_Gacha_Exporter) (MIT), [StarDB](https://stardb.gg) / `Golumpa/nte-exporter`, and [wuwa-gacha-export](https://github.com/h-void/wuwa-gacha-export).
- Independent fan-made open-source tool, not affiliated with **Hotta Studio** or **Perfect World Games**. Zero game art is bundled in this repository. Licensed under [MIT](../LICENSE).
