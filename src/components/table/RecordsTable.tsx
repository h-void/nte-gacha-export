import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { GachaRecord, Rarity } from "@/api/bridge";
import { ItemAvatar } from "@/components/ItemAvatar";
import { Badge } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

type RarityFilter = "all" | "S" | "A" | "B";

const ROW_HEIGHT = 44;
const VIEWPORT_HEIGHT = 480;
const OVERSCAN = 10;

function rowToneClass(rarity: Rarity): string {
  if (rarity === "S") {
    return "bg-amber-500/8 text-amber-700 dark:text-amber-300";
  }
  if (rarity === "A") {
    return "bg-violet-500/6 text-violet-700 dark:text-violet-300";
  }
  return "text-foreground";
}

function rarityBadgeVariant(rarity: Rarity): "s" | "a" | "b" | "default" {
  if (rarity === "S") return "s";
  if (rarity === "A") return "a";
  if (rarity === "B") return "b";
  return "default";
}

export function RecordsTable({ records }: { records: GachaRecord[] }) {
  const { t } = useTranslation();
  const itemNames = useAppStore((s) => s.itemNames);
  const itemIcons = useAppStore((s) => s.itemIcons);
  const [searchQuery, setSearchQuery] = useState("");
  const [rarityFilter, setRarityFilter] = useState<RarityFilter>("all");
  const [scrollTop, setScrollTop] = useState(0);

  const filteredRows = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return records.filter((rec) => {
      if (rarityFilter !== "all" && rec.rarity !== rarityFilter) return false;
      if (!q) return true;
      const displayName = (itemNames[rec.item_id] || rec.raw_name || rec.item_id).toLowerCase();
      return (
        displayName.includes(q) ||
        rec.item_id.toLowerCase().includes(q) ||
        rec.obtained_at.toLowerCase().includes(q)
      );
    });
  }, [records, rarityFilter, searchQuery, itemNames]);

  const totalHeight = filteredRows.length * ROW_HEIGHT;
  const maxScroll = Math.max(0, totalHeight - VIEWPORT_HEIGHT);
  const clampedScrollTop = Math.min(scrollTop, maxScroll);
  const startIndex = Math.max(0, Math.floor(clampedScrollTop / ROW_HEIGHT) - OVERSCAN);
  const endIndex = Math.min(
    filteredRows.length,
    Math.ceil((clampedScrollTop + VIEWPORT_HEIGHT) / ROW_HEIGHT) + OVERSCAN,
  );
  const visibleSlice = filteredRows.slice(startIndex, endIndex);

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="relative w-full max-w-xs">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => {
              setSearchQuery(e.target.value);
              setScrollTop(0);
            }}
            placeholder={t("history.searchPlaceholder")}
            className="h-8 w-full rounded-lg border border-border bg-card pl-8 pr-3 text-xs text-foreground outline-none focus:border-amber-500"
          />
        </div>

        <div className="flex rounded-lg bg-muted p-0.5 text-xs">
          {(
            [
              ["all", t("history.allRarity")],
              ["S", "S"],
              ["A", "A"],
              ["B", "B"],
            ] as const
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              onClick={() => {
                setRarityFilter(value);
                setScrollTop(0);
              }}
              className={cn(
                "cursor-pointer rounded-md px-2.5 py-1 font-medium transition-colors",
                rarityFilter === value
                  ? "bg-card text-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="overflow-hidden rounded-xl border border-border bg-card">
        <div className="grid grid-cols-[175px_1fr_84px_120px_72px] border-b border-border bg-muted/60 px-4 py-2.5 text-xs font-semibold text-muted-foreground">
          <div>{t("history.colTime")}</div>
          <div>{t("history.colItem")}</div>
          <div>{t("history.colRarity")}</div>
          <div>{t("history.colRoll")}</div>
          <div>{t("history.colPull")}</div>
        </div>

        <div
          className="overflow-auto"
          style={{ height: `${VIEWPORT_HEIGHT}px` }}
          onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
        >
          {filteredRows.length === 0 ? (
            <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
              {t("stats.noData")}
            </div>
          ) : (
            <div className="relative w-full" style={{ height: `${totalHeight}px` }}>
              {visibleSlice.map((rec, offset) => {
                const rowIdx = startIndex + offset;
                const displayName = itemNames[rec.item_id] || rec.raw_name || rec.item_id;
                return (
                  <div
                    key={rec.record_id}
                    className={cn(
                      "absolute left-0 top-0 grid w-full grid-cols-[175px_1fr_84px_120px_72px] items-center border-b border-border/50 px-4 text-xs hover:bg-accent/40",
                      rowToneClass(rec.rarity),
                    )}
                    style={{
                      height: `${ROW_HEIGHT}px`,
                      transform: `translateY(${rowIdx * ROW_HEIGHT}px)`,
                    }}
                  >
                    <div className="truncate pr-2 font-mono text-xs text-muted-foreground tabular-nums">
                      {rec.obtained_at}
                    </div>
                    <div className="flex min-w-0 items-center gap-2 pr-2">
                      <ItemAvatar
                        name={displayName}
                        rarity={rec.rarity}
                        category={rec.category}
                        iconSrc={itemIcons[rec.item_id]}
                        size="sm"
                      />
                      <span className="truncate font-medium">{displayName}</span>
                    </div>
                    <div className="pr-2">
                      <Badge variant={rarityBadgeVariant(rec.rarity)}>{rec.rarity}</Badge>
                    </div>
                    <div className="truncate pr-2 text-xs text-muted-foreground tabular-nums">
                      {rec.roll_points ? `🎲 ${rec.roll_points}` : rec.roll_type}
                    </div>
                    <div className="text-xs">{rec.counts_as_pull ? "✓" : "—"}</div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
