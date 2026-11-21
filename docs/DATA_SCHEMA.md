# Data Schema & Deduplication Specification

## Primary Format (`nte-gacha-record` v1.0)

```json
{
  "schema": "nte-gacha-record",
  "schema_version": "1.0",
  "exported_at": "2026-11-20T20:00:00Z",
  "app": { "name": "nte-gacha-export", "version": "0.1.0" },
  "profile": {
    "profile_id": "default",
    "uid": "218216016349",
    "label": "Main Account",
    "region": "CN",
    "timezone_offset": "+08:00"
  },
  "pools": {
    "limited_character": [],
    "standard_character": [],
    "arc_research": [],
    "mystery_box": []
  }
}
```

### Pool Groups & Verified Rules

| `pool_group` | Hard S-Pity | Featured UP Hard Pity | Featured Win Rate | Pull Counting Rule |
| :--- | :---: | :---: | :---: | :--- |
| `limited_character` | 90 | 90 (No 50/50) | 100% | Excludes `points_gift` (`集点赠礼`) and `slumberland` (`沉眠地`) / `chase_reward` |
| `standard_character` | 90 | — | — | Excludes `points_gift` and `slumberland` / `chase_reward` |
| `arc_research` | 60 | 80 (`UpGuaranteeCnt`) | 25% (25/75 + guarantee) | Fixed 10-pulls sharing one second-level timestamp |
| `mystery_box` | 15 (finite) | — | Dynamic remaining weights | Single draws; in-game log keeps only latest 200 entries |

### Record Fields

- `record_id`: First 32 hex chars of `SHA-256` over semantic tuple + same-second occurrence index.
- `pool_group`: `limited_character` | `standard_character` | `arc_research` | `mystery_box`
- `banner_id` / `occurrence_id`: Optional resolved banner & rerun window identifier.
- `obtained_at`: Normalized `YYYY-MM-DD HH:MM:SS` timestamp.
- `event_ordinal`: 0-based stable position within records sharing the exact same `obtained_at` timestamp (newest-first display order).
- `item_id`: Canonical cross-locale identifier from `dict-pack/core.json` (matched case-insensitively).
- `raw_name`: Fallback English / imported display name (UI renders dynamically from `dict-pack/locales/*.json` for all 9 official locales).
- `category`: `character` | `arc` | `outfit` | `glider` | `vehicle` | `vehicle_module` | `item` | `unknown`
- `rarity`: `S` | `A` | `B` | `unknown`
- `quantity`: Positive integer (default `1`).
- `roll_type`: `dice` | `points_gift` | `slumberland` | `chase_reward` | `arc_pull` | `mystery_single`
- `roll_points`: Optional `1..=6` for Monopoly dice rolls.
- `counts_as_pull`: Boolean (`true` for `dice`, `arc_pull`, `mystery_single`; `false` for `points_gift`, `slumberland`, `chase_reward`).

## Cross-Batch Incremental Merge

Because NTE does not expose a unique server-side roll ID and expires in-game history after 6 months (200 rows for Mystery Box):

1. Existing records strictly older than the incoming scan's oldest timestamp are **always preserved** (never truncated when older pulls age out in-game).
2. Within each `(pool_group, obtained_at)` event group, incoming records merge with existing records by comparing ordered semantic signatures while allowing partial 10-pull groups split across page boundaries to be completed cleanly.
3. Before writing updated profile data, `nte-store` snapshots the previous JSON into `backups/<profile_id>-<timestamp>.json` (retaining the latest 20 snapshots).

## Community Format Compatibility (Read-Only Import)

- **`nte-history-export` v1** (`Golumpa/nte-exporter` / `RishiMenon2004/nte-exporter`)
- **`nte-gacha-export` v2.1** (`Anong0u0/NTE_Gacha_Exporter`)
