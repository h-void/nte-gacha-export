#!/usr/bin/env python3
"""Sync 9-locale NTE dictionary pack from Waifus-Grace/NTE_Assets.

Zero external dependencies (Python 3.11+ standard library only).

Usage:
  python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack
  python3 tools/sync-dict/sync_dict.py --assets-root /path/to/NTE_Assets --out dict-pack
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

GITHUB_RAW_BASE = "https://raw.githubusercontent.com/Waifus-Grace/NTE_Assets/main/"
GITHUB_API_CONTENTS_BASE = "https://api.github.com/repos/Waifus-Grace/NTE_Assets/contents/"
USER_AGENT = "nte-gacha-export-sync-dict/1.0"

LOCALES = [
    "de",
    "en",
    "es",
    "fr",
    "ja",
    "ko",
    "ru",
    "zh-Hans",
    "zh-Hant",
]

DEFAULT_OCCURRENCES_PATH = Path(__file__).with_name("banner-occurrences.json")

LABEL_KEYS: list[tuple[str, str, str]] = [
    ("limited_board", "ST_Ui", "BPUI_LotteryDiceRecord_xiandingqipan"),
    ("standard_board", "ST_Ui", "BPUI_LotteryDiceRecord_biaozhunqipan"),
    ("board_type", "ST_Ui", "BPUI_LotteryDiceRecord_qipanleixing"),
    ("arc_research", "ST_Ui", "UW_LotteryBase_BP_Hupanyanmu"),
    ("arc_research_program", "ST_Ui", "ui_forkshop_03"),
    ("arc_records", "ST_Ui", "ui_forkshop_10"),
    ("mystery_box_record", "ST_Ui", "BPUI_GashaponRecord_Record"),
    ("dice_roll_records", "ST_Ui", "UI_Lottery_GachaDetails_Zhitoujilu"),
    ("points_gift", "ST_Ui", "BPUI_LotteryResult_jidianzengli"),
    ("slumberland", "ST_Ui", "BPUI_LotteryResult_chenmiandi"),
    ("col_roll_result", "ST_Ui", "BPUI_LotteryDiceRecord_touzhidianshu"),
    ("col_item_name", "ST_Ui", "BPUI_LotteryDiceRecord_daojumingcheng"),
    ("col_time", "ST_Ui", "BPUI_GashaponRecord_time"),
    ("col_quantity", "ST_Ui", "BPUI_ConsumableUse_UseNumber"),
    ("prefix_character", "ST_Common", "item_type_3"),
    ("prefix_arc", "ST_Common", "item_type_5"),
    ("prefix_outfit", "ST_Common", "item_type_8"),
    ("prefix_glider", "ST_Ui", "ui_appearance_02"),
    ("prefix_item", "ST_Common", "item_type_2"),
    ("prefix_vehicle_module", "ST_Common", "item_type_10"),
]

RICH_TAG_RE = re.compile(r"</?(?:[A-Za-z0-9_#=\-\s]+)?>")


class AssetLoader:
    def __init__(self, assets_root: Path | None, from_github: bool) -> None:
        self.assets_root = assets_root
        self.from_github = from_github

    def load_json(self, rel_path: str) -> Any:
        if self.assets_root is not None:
            p = self.assets_root / rel_path
            if not p.exists():
                return None
            return json.loads(p.read_text(encoding="utf-8"))
        if self.from_github:
            url = GITHUB_RAW_BASE + rel_path
            for attempt in range(3):
                req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
                try:
                    with urllib.request.urlopen(req, timeout=60) as resp:
                        return json.loads(resp.read().decode("utf-8"))
                except urllib.error.HTTPError as exc:
                    if exc.code == 404:
                        return None
                    if attempt == 2:
                        raise
                except (TimeoutError, urllib.error.URLError):
                    if attempt == 2:
                        raise
        raise RuntimeError("Pass either --assets-root or --from-github")

    def list_json_files(self, rel_dir: str, prefix: str = "") -> list[str]:
        if self.assets_root is not None:
            d = self.assets_root / rel_dir
            if not d.is_dir():
                return []
            return sorted(
                f"{rel_dir}/{p.name}"
                for p in d.iterdir()
                if p.is_file() and p.name.startswith(prefix) and p.name.endswith(".json")
            )
        if self.from_github:
            url = GITHUB_API_CONTENTS_BASE + rel_dir
            req = urllib.request.Request(
                url,
                headers={"User-Agent": USER_AGENT, "Accept": "application/vnd.github+json"},
            )
            try:
                with urllib.request.urlopen(req, timeout=30) as resp:
                    entries = json.loads(resp.read().decode("utf-8"))
                if isinstance(entries, list):
                    return sorted(
                        f"{rel_dir}/{e['name']}"
                        for e in entries
                        if isinstance(e, dict)
                        and isinstance(e.get("name"), str)
                        and e["name"].startswith(prefix)
                        and e["name"].endswith(".json")
                    )
            except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError):
                return []
        return []


def extract_rows(doc: Any) -> dict[str, dict[str, Any]]:
    if doc is None:
        return {}
    if isinstance(doc, list) and doc and isinstance(doc[0], dict):
        rows = doc[0].get("Rows")
        return rows if isinstance(rows, dict) else {}
    if isinstance(doc, dict):
        rows = doc.get("Rows")
        return rows if isinstance(rows, dict) else doc
    return {}


def clean_text(raw: str | None) -> str | None:
    if not raw:
        return None
    cleaned = RICH_TAG_RE.sub("", raw).replace("\r", " ").replace("\n", " ")
    cleaned = re.sub(r"\s+", " ", cleaned).strip()
    return cleaned or None


def map_quality_to_rarity(quality: str | None) -> str:
    if not quality:
        return "B"
    q = quality.upper()
    if "ORANGE" in q or "GOLD" in q or "RED" in q:
        return "S"
    if "PURPLE" in q:
        return "A"
    if "BLUE" in q or "GREEN" in q or "WHITE" in q:
        return "B"
    return "B"


def resolve_text_ref(ref: Any, loc: dict[str, dict[str, str]], fallback_loc: dict[str, dict[str, str]]) -> str | None:
    if ref is None:
        return None
    if isinstance(ref, str):
        return clean_text(ref)
    if not isinstance(ref, dict):
        return None
    inv = ref.get("CultureInvariantString")
    if isinstance(inv, str) and inv.strip():
        return clean_text(inv)
    key = ref.get("Key")
    table_id = ref.get("TableId")
    namespace = None
    if isinstance(table_id, str) and table_id:
        tail = table_id.rsplit("/", 1)[-1]
        namespace = tail.rsplit(".", 1)[-1] if "." in tail else tail
    if isinstance(key, str) and key:
        for ns in (namespace, ""):
            if ns is None:
                continue
            val = loc.get(ns, {}).get(key)
            if isinstance(val, str) and val.strip():
                return clean_text(val)
        for ns in (namespace, ""):
            if ns is None:
                continue
            val_fb = fallback_loc.get(ns, {}).get(key)
            if isinstance(val_fb, str) and val_fb.strip():
                return clean_text(val_fb)
    for k in ("LocalizedString", "SourceString"):
        val = ref.get(k)
        if isinstance(val, str) and val.strip():
            return clean_text(val)
    return None


def collect_referenced_item_ids(tables: dict[str, dict[str, dict[str, Any]]]) -> tuple[dict[str, set[str]], dict[str, list[str]]]:
    """Return (item_id -> pool_tags, fork_pool_id -> pickup_item_ids)."""
    pool_tags: dict[str, set[str]] = {}

    def add(item_id: str | None, tag: str) -> None:
        if not item_id or not isinstance(item_id, str):
            return
        item_id = item_id.strip()
        if not item_id or item_id == "None" or item_id.startswith("Characterawaken_"):
            return
        pool_tags.setdefault(item_id, set()).add(tag)

    # 1. All playable characters in DT_Character + GachaIllustrate
    for cid in tables["character"]:
        add(cid, "monopoly")
    for gid in tables["gacha_illustrate"]:
        add(gid, "monopoly")

    # 2. All dynamically discovered DT_LotteryDataTable_*.json tables
    for row in tables["lottery_tables"].values():
        for bucket in ("SSRItems", "SRItems", "RItems", "NItems"):
            for entry in row.get(bucket) or []:
                if isinstance(entry, dict):
                    add(entry.get("ItemID"), "monopoly")

    # 3. All Arcs (Fork items)
    for fid in tables["fork_item"]:
        add(fid, "arc_research")

    # 4. Fork lottery pool definitions & pickup IDs
    fork_pickups: dict[str, list[str]] = {}
    for pool_id, row in tables["fork_pool"].items():
        if not pool_id.startswith("ForkLottery_"):
            continue
        pickups: list[str] = []
        for field in ("UpItemID", "ShowForkID", "UpForkID", "ItemID"):
            v = row.get(field)
            if isinstance(v, str) and v and v != "None":
                pickups.append(v)
                add(v, "arc_research")
        for field in ("UpItemIDList", "ShowItemList", "UpItems"):
            arr = row.get(field)
            if isinstance(arr, list):
                for el in arr:
                    if isinstance(el, str) and el and el != "None":
                        pickups.append(el)
                        add(el, "arc_research")
                    elif isinstance(el, dict) and isinstance(el.get("ItemID"), str):
                        pickups.append(el["ItemID"])
                        add(el["ItemID"], "arc_research")
        fork_pickups[pool_id] = sorted(set(pickups))

    # 5. DropSequence entries for gacha / fork / monopoly
    for row_id, row in tables["drop_sequence"].items():
        low = row_id.lower()
        if any(k in low for k in ("gacha", "lottery", "fork", "monopoly")):
            tag = "arc_research" if "fork" in low else "monopoly"
            add(row.get("ItemID"), tag)

    # 6. Monopoly cell rewards
    for row in tables["monopoly_cell"].values():
        for field in ("ItemID", "RewardItemID", "DropItemID"):
            add(row.get(field), "monopoly")

    # 7. Mystery Box (GashaponLotteryGlobal)
    for row in tables["gashapon_global"].values():
        for gift in row.get("GiftList") or []:
            if isinstance(gift, dict):
                add(gift.get("ItemID"), "mystery_box")

    return pool_tags, fork_pickups


def build_core_items(
    pool_tags: dict[str, set[str]],
    tables: dict[str, dict[str, dict[str, Any]]],
) -> tuple[dict[str, dict[str, Any]], dict[str, tuple[str, dict[str, Any]]]]:
    """Build core item metadata and retain lookup rows for localization."""
    # Case-insensitive indices across source tables
    idx_character = {k.lower(): (k, v) for k, v in tables["character"].items()}
    idx_fork = {k.lower(): (k, v) for k, v in tables["fork_item"].items()}
    idx_appearance = {k.lower(): (k, v) for k, v in tables["appearance"].items()}
    idx_vehicle = {k.lower(): (k, v) for k, v in tables["vehicle"].items()}
    idx_vehicle_item = {k.lower(): (k, v) for k, v in tables["vehicle_item"].items()}
    idx_vehicle_mod = {k.lower(): (k, v) for k, v in tables["vehicle_module"].items()}
    idx_inventory = {k.lower(): (k, v) for k, v in tables["inventory"].items()}
    idx_capital = {k.lower(): (k, v) for k, v in tables["capital"].items()}

    # Mystery box rarity hint (bRare -> S)
    mystery_rare: set[str] = set()
    for row in tables["gashapon_global"].values():
        for gift in row.get("GiftList") or []:
            if isinstance(gift, dict) and gift.get("bRare") and isinstance(gift.get("ItemID"), str):
                mystery_rare.add(gift["ItemID"].lower())

    items: dict[str, dict[str, Any]] = {}
    sources: dict[str, tuple[str, dict[str, Any]]] = {}

    for raw_id in sorted(pool_tags.keys()):
        low = raw_id.lower()
        tags = sorted(pool_tags[raw_id])

        if low in idx_character:
            canon, row = idx_character[low]
            category = "character"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            src = ("character", row)
        elif low in idx_fork:
            canon, row = idx_fork[low]
            category = "arc"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            src = ("arc", row)
        elif low in idx_appearance:
            canon, row = idx_appearance[low]
            ap_type = str(row.get("AppearanceType", "")).lower()
            category = "glider" if "glider" in ap_type or "huaxiang" in low else "outfit"
            rarity = map_quality_to_rarity(row.get("ItemQuality") or row.get("Quality"))
            src = (category, row)
        elif low in idx_vehicle_item:
            canon, row = idx_vehicle_item[low]
            category = "vehicle"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            if low in mystery_rare:
                rarity = "S"
            src = ("vehicle", row)
        elif low in idx_vehicle:
            canon, row = idx_vehicle[low]
            category = "vehicle"
            rarity = "S" if low in mystery_rare else map_quality_to_rarity(row.get("ItemQuality"))
            src = ("vehicle_data", row)
        elif low in idx_vehicle_mod:
            canon, row = idx_vehicle_mod[low]
            category = "vehicle_module"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            src = ("vehicle_module", row)
        elif low in idx_inventory:
            canon, row = idx_inventory[low]
            if low.startswith("fashion_character_"):
                category = "outfit"
            elif low.startswith("fashion_vehicle_"):
                category = "vehicle_module"
            elif "glider" in low or "huaxiang" in low:
                category = "glider"
            else:
                category = "item"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            if low in mystery_rare:
                rarity = "S"
            src = (category, row)
        elif low in idx_capital:
            canon, row = idx_capital[low]
            category = "item"
            rarity = map_quality_to_rarity(row.get("ItemQuality"))
            src = ("item", row)
        else:
            continue

        if canon in items:
            merged_tags = sorted(set(items[canon]["pool_tags"]) | set(tags))
            items[canon]["pool_tags"] = merged_tags
        else:
            entry_meta: dict[str, Any] = {
                "category": category,
                "rarity": rarity,
                "pool_tags": tags,
            }
            icon_rel = extract_icon_path(src[0], src[1])
            if icon_rel:
                entry_meta["icon"] = icon_rel
            items[canon] = entry_meta
            sources[canon] = src

    return items, sources


def _asset_path_to_rel_png(raw: Any) -> str | None:
    path = raw.get("AssetPathName") if isinstance(raw, dict) else raw
    if not isinstance(path, str):
        return None
    path = path.strip()
    if not path or path == "None" or ".." in path:
        return None
    if path.startswith("/Game/UI/"):
        rel = path[len("/Game/UI/") :]
    elif path.startswith("/Game/"):
        rel = path[len("/Game/") :]
    else:
        return None
    # Strip UE object suffix `/Foo/Bar.Bar` -> `/Foo/Bar`
    if "." in rel.rsplit("/", 1)[-1]:
        rel = rel.rsplit(".", 1)[0]
    rel = rel.lstrip("/")
    if not (rel.startswith("UI_Icon/") or rel.startswith("UI/")):
        return None
    return f"{rel}.png"


def extract_icon_path(kind: str, row: dict[str, Any]) -> str | None:
    if kind == "character":
        fields = ("ItemIconBig", "ItemIcon", "ItemIconSmall", "HeadIconBig", "HeadIcon")
    elif kind in ("outfit", "glider"):
        fields = ("HeadIconBig", "HeadIcon", "ItemIcon", "DisplayIcon", "SmallPortraitImg")
    else:
        fields = ("ItemIcon", "ItemIconBig", "ItemIconSmall", "Icon")
    for field in fields:
        rel = _asset_path_to_rel_png(row.get(field))
        if rel:
            return rel
    return None


def localize_item_name(
    kind: str,
    row: dict[str, Any],
    loc: dict[str, dict[str, str]],
    fallback_loc: dict[str, dict[str, str]],
) -> str | None:
    if kind == "vehicle_data":
        return resolve_text_ref(row.get("Name"), loc, fallback_loc)
    if kind == "vehicle_module":
        return resolve_text_ref(row.get("ModuleName") or row.get("ItemName"), loc, fallback_loc)
    return resolve_text_ref(row.get("ItemName") or row.get("Name"), loc, fallback_loc)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    h.update(path.read_bytes())
    return h.hexdigest()


def write_json(path: Path, payload: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def load_banner_occurrences(path: Path) -> tuple[list[dict[str, Any]], str]:
    if not path.exists():
        return ([], "unknown")
    doc = json.loads(path.read_text(encoding="utf-8"))
    occurrences = doc.get("occurrences", []) if isinstance(doc, dict) else []
    versions = [
        str(o.get("version", "")).rstrip("+")
        for o in occurrences
        if isinstance(o, dict) and o.get("version")
    ]
    latest = max(
        versions,
        key=lambda v: tuple(int(p) if p.isdigit() else 0 for p in v.split(".")),
        default="unknown",
    )
    return (occurrences, latest)


def main() -> int:
    parser = argparse.ArgumentParser(description="Build 9-locale NTE dict-pack from Waifus-Grace/NTE_Assets")
    parser.add_argument("--assets-root", type=Path, default=None, help="Local path to NTE_Assets checkout")
    parser.add_argument("--from-github", action="store_true", help="Fetch JSON tables directly from GitHub raw")
    parser.add_argument("--out", type=Path, default=Path("dict-pack"), help="Output directory (default: dict-pack)")
    parser.add_argument(
        "--occurrences",
        type=Path,
        default=DEFAULT_OCCURRENCES_PATH,
        help="External banner-occurrences.json schedule file",
    )
    args = parser.parse_args()

    if args.assets_root is None and not args.from_github:
        parser.error("Specify either --assets-root or --from-github")

    loader = AssetLoader(args.assets_root, args.from_github)
    print("Loading NTE_Assets DataTables...", file=sys.stderr)

    lottery_rows: dict[str, dict[str, Any]] = {}
    for rel_table in loader.list_json_files("DataTable/Gacha", prefix="DT_LotteryDataTable_"):
        for row_k, row_v in extract_rows(loader.load_json(rel_table)).items():
            lottery_rows[f"{rel_table}:{row_k}"] = row_v

    raw_tables = {
        "character": extract_rows(loader.load_json("DataTable/Character/DT_Character.json")),
        "appearance": extract_rows(loader.load_json("DataTable/Character/Appearance/DT_AppearanceData.json")),
        "fork_item": extract_rows(loader.load_json("DataTable/Fork/DT_ForkItemData.json")),
        "fork_pool": extract_rows(loader.load_json("DataTable/Fork/DT_ForkLotteryPoolData.json")),
        "gacha_illustrate": extract_rows(loader.load_json("DataTable/Gacha/GachaIllustrate.json")),
        "lottery_tables": lottery_rows,
        "gashapon_global": extract_rows(loader.load_json("DataTable/GashaponLottery/DT_GashaponLotteryGlobal.json")),
        "gashapon_data": extract_rows(loader.load_json("DataTable/GashaponLottery/DT_GashaponLotteryData.json")),
        "inventory": extract_rows(loader.load_json("DataTable/Inventory/DT_ItemConfig.json")),
        "capital": extract_rows(loader.load_json("DataTable/Inventory/DT_CapitalItemConfig.json")),
        "monopoly_cell": extract_rows(loader.load_json("DataTable/Monopoly/DT_MonopolyCellDataTable.json")),
        "vehicle": extract_rows(loader.load_json("DataTable/Vehicle/DT_VehicleData.json")),
        "vehicle_item": extract_rows(loader.load_json("DataTable/Vehicle/DT_VehicleItemData.json")),
        "vehicle_module": extract_rows(loader.load_json("DataTable/Vehicle/DT_vehicleModuleData.json")),
        "drop_group": extract_rows(loader.load_json("DataTable/Drop/Client/ClientDropGroupDataTable.json")),
        "drop_sequence": extract_rows(loader.load_json("DataTable/Drop/DropSequenceDataTable.json")),
    }

    pool_tags, fork_pickups = collect_referenced_item_ids(raw_tables)
    core_items, item_sources = build_core_items(pool_tags, raw_tables)
    print(f"Resolved {len(core_items)} canonical gacha items.", file=sys.stderr)

    # Extract Fork UpGuaranteeCnt if uniform
    fork_up_pity = 80
    for pid, row in raw_tables["fork_pool"].items():
        if pid.startswith("ForkLottery_") and isinstance(row.get("UpGuaranteeCnt"), int):
            fork_up_pity = row["UpGuaranteeCnt"]
            break

    pools_meta: dict[str, Any] = {
        "CardPool_Character": {"pool_group": "limited_character", "rule_id": "monopoly_limited"},
        "CardPool_NewRole": {"pool_group": "standard_character", "rule_id": "monopoly_standard"},
        "Gashapon_MysteryBox": {"pool_group": "mystery_box", "rule_id": "mystery_box"},
    }
    for fpid, pickups in sorted(fork_pickups.items()):
        pools_meta[fpid] = {
            "pool_group": "arc_research",
            "rule_id": "fork_lottery_s",
            "pickup_item_ids": pickups,
        }

    core_doc = {
        "schema": "nte-dict-core",
        "schema_version": 1,
        "gacha_rules": {
            "monopoly_limited": {
                "rule_id": "monopoly_limited",
                "pool_group": "limited_character",
                "hard_pity_s": 90,
                "soft_pity_start_s": 70,
                "hard_up_pity_s": 90,
                "pickup_win_rate_s": 100,
                "has_guarantee_s": False,
                "carry_scope": "pool_group",
            },
            "monopoly_standard": {
                "rule_id": "monopoly_standard",
                "pool_group": "standard_character",
                "hard_pity_s": 90,
                "soft_pity_start_s": 70,
                "hard_up_pity_s": None,
                "pickup_win_rate_s": None,
                "has_guarantee_s": False,
                "carry_scope": "pool_group",
            },
            "fork_lottery_s": {
                "rule_id": "fork_lottery_s",
                "pool_group": "arc_research",
                "hard_pity_s": 60,
                "soft_pity_start_s": None,
                "hard_up_pity_s": fork_up_pity,
                "pickup_win_rate_s": 25,
                "has_guarantee_s": True,
                "carry_scope": "pool_group",
            },
            "mystery_box": {
                "rule_id": "mystery_box",
                "pool_group": "mystery_box",
                "hard_pity_s": 15,
                "soft_pity_start_s": None,
                "hard_up_pity_s": 15,
                "pickup_win_rate_s": None,
                "has_guarantee_s": False,
                "carry_scope": "event_rotation",
            },
        },
        "pools": pools_meta,
        "items": core_items,
    }

    occurrences_list, inferred_game_version = load_banner_occurrences(args.occurrences)
    occurrences_doc = {
        "schema": "nte-banner-occurrences",
        "schema_version": 1,
        "occurrences": occurrences_list,
    }

    # Load English fallback localization first
    en_loc = loader.load_json("Localization/en/game.json") or {}

    out_dir: Path = args.out
    write_json(out_dir / "core.json", core_doc)
    write_json(out_dir / "banner-occurrences.json", occurrences_doc)

    generated_files: list[str] = ["core.json", "banner-occurrences.json"]

    for locale in LOCALES:
        print(f"Building locale: {locale}...", file=sys.stderr)
        loc = en_loc if locale == "en" else (loader.load_json(f"Localization/{locale}/game.json") or {})

        labels: dict[str, str] = {}
        for label_id, ns, key in LABEL_KEYS:
            val = clean_text(loc.get(ns, {}).get(key)) or clean_text(en_loc.get(ns, {}).get(key))
            if val:
                labels[label_id] = val

        prefix_by_cat = {
            "character": labels.get("prefix_character", ""),
            "arc": labels.get("prefix_arc", ""),
            "outfit": labels.get("prefix_outfit", ""),
            "glider": labels.get("prefix_glider", ""),
            "vehicle_module": labels.get("prefix_vehicle_module", ""),
            "item": labels.get("prefix_item", ""),
        }

        loc_items: dict[str, dict[str, str]] = {}
        for item_id, (kind, row) in sorted(item_sources.items()):
            bare = localize_item_name(kind, row, loc, en_loc)
            if not bare:
                continue
            cat = core_items[item_id]["category"]
            prefix = prefix_by_cat.get(cat, "")
            prefixed = f"{prefix}·{bare}" if prefix and cat != "vehicle" else bare
            loc_items[item_id] = {
                "name": bare,
                "prefixed_name": prefixed,
            }

        loc_banners: dict[str, str] = {}
        # Fork pools
        for fpid, row in sorted(raw_tables["fork_pool"].items()):
            if not fpid.startswith("ForkLottery_"):
                continue
            title = resolve_text_ref(row.get("ShowText1") or row.get("Name"), loc, en_loc)
            if title:
                loc_banners[fpid] = title
        # Mystery box events
        for mb_id in sorted(raw_tables["gashapon_global"].keys()):
            title = (
                clean_text(loc.get("ST_Ui", {}).get(f"{mb_id}_title"))
                or clean_text(loc.get("ST_Ui", {}).get(f"{mb_id}_name"))
                or clean_text(en_loc.get("ST_Ui", {}).get(f"{mb_id}_title"))
            )
            if title:
                loc_banners[mb_id] = title
        # Monopoly banner titles from ST_Ui.Lottery_Kachimingcheng_*
        st_ui = loc.get("ST_Ui", {})
        for k, v in sorted(st_ui.items()):
            if k.startswith("Lottery_Kachimingcheng_"):
                cleaned = clean_text(v)
                if cleaned:
                    loc_banners[k] = cleaned

        locale_doc = {
            "schema": "nte-dict-locale",
            "schema_version": 1,
            "locale": locale,
            "labels": labels,
            "banners": loc_banners,
            "items": loc_items,
        }
        rel = f"locales/{locale}.json"
        write_json(out_dir / rel, locale_doc)
        generated_files.append(rel)

    now = dt.datetime.now(dt.timezone.utc)
    checksums = {rel: sha256_file(out_dir / rel) for rel in sorted(generated_files)}
    manifest_doc = {
        "schema": "nte-dict-manifest",
        "schema_version": 1,
        "pack_version": now.strftime("%Y.%m.%d"),
        "generated_at": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "game_version": inferred_game_version,
        "source": "Waifus-Grace/NTE_Assets",
        "locales": LOCALES,
        "item_count": len(core_items),
        "checksums_sha256": checksums,
    }
    write_json(out_dir / "manifest.json", manifest_doc)
    print(f"Done! Wrote dict-pack to {out_dir} ({len(core_items)} items, {len(LOCALES)} locales).", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
