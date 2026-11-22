import { Calendar, Sparkles } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { BannerSegmentStats, PoolStats } from "@/api/bridge";
import { ItemAvatar } from "@/components/ItemAvatar";
import { Card } from "@/components/ui/primitives";
import { resolveBannerRefDisplay, resolveSegmentTitle } from "@/lib/analytics";
import { cn } from "@/lib/utils";

interface BannerBreakdownProps {
  stats: PoolStats;
  bannerNames: Record<string, string>;
  itemNames: Record<string, string>;
  itemIcons: Record<string, string>;
}

function pityBadgeTone(pityUsed: number, hardPity: number, softStart?: number): string {
  const hot = softStart ?? Math.round(hardPity * 0.75);
  const lucky = Math.max(10, Math.round(hardPity * 0.35));
  if (pityUsed <= lucky) {
    return "bg-emerald-500/18 text-emerald-700 dark:bg-emerald-400/20 dark:text-emerald-200";
  }
  if (pityUsed < hot) {
    return "bg-amber-500/18 text-amber-800 dark:bg-amber-400/20 dark:text-amber-200";
  }
  return "bg-rose-500/18 text-rose-700 dark:bg-rose-400/20 dark:text-rose-200";
}

function formatDateSpan(seg: BannerSegmentStats): string {
  const from = seg.active_from ?? seg.earliest_time;
  const until = seg.active_until ?? seg.latest_time;
  if (from && until) {
    const a = from.slice(0, 10);
    const b = until.slice(0, 10);
    return a === b ? a : `${a} ~ ${b}`;
  }
  return (from ?? until ?? "").slice(0, 10);
}

export function BannerBreakdown({
  stats,
  bannerNames,
  itemNames,
  itemIcons,
}: BannerBreakdownProps) {
  const { t } = useTranslation();
  const hasRealBannerPhases = useMemo(
    () => stats.banner_segments.some((s) => !s.is_monthly_fallback),
    [stats.banner_segments],
  );
  const [preferredMode, setPreferredMode] = useState<"banner" | "month">("banner");
  const [sortBy, setSortBy] = useState<"time" | "pulls">("time");
  const [onlyWithS, setOnlyWithS] = useState(false);

  const effectiveMode = hasRealBannerPhases ? preferredMode : "month";
  const rawSegments = effectiveMode === "banner" ? stats.banner_segments : stats.monthly_segments;

  const segments = useMemo(() => {
    const filtered = onlyWithS ? rawSegments.filter((s) => s.s_count > 0) : rawSegments;
    if (sortBy === "pulls") {
      return filtered.toSorted((a, b) => b.total_pulls - a.total_pulls);
    }
    return filtered;
  }, [rawSegments, onlyWithS, sortBy]);

  const maxPulls = useMemo(
    () => segments.reduce((acc, s) => Math.max(acc, s.total_pulls), 1),
    [segments],
  );

  if (stats.total_records === 0) {
    return null;
  }

  const hardPity = stats.rule.hard_pity_s;
  const softStart = stats.rule.soft_pity_start_s;

  return (
    <Card className="p-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="flex items-center gap-2 text-sm font-bold text-foreground">
            <Calendar className="h-4 w-4 text-amber-500" />
            <span>{t("stats.phaseBreakdown")}</span>
            <span className="rounded-full bg-muted px-2 py-0.5 text-[11px] font-semibold text-muted-foreground tabular-nums">
              {segments.length}
            </span>
          </h3>
          <p className="mt-0.5 text-[11px] text-muted-foreground">{t("stats.phaseCarriedHint")}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {hasRealBannerPhases && (
            <div className="inline-flex rounded-lg border border-border bg-muted/60 p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setPreferredMode("banner")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  effectiveMode === "banner"
                    ? "bg-card text-foreground shadow-xs"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("stats.phaseModeBanner")}
              </button>
              <button
                type="button"
                onClick={() => setPreferredMode("month")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  effectiveMode === "month"
                    ? "bg-card text-foreground shadow-xs"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("stats.phaseModeMonth")}
              </button>
            </div>
          )}

          <div className="inline-flex rounded-lg border border-border bg-muted/60 p-0.5 text-[11px]">
            <button
              type="button"
              onClick={() => setSortBy("time")}
              className={cn(
                "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                sortBy === "time"
                  ? "bg-card text-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t("stats.phaseSortTime")}
            </button>
            <button
              type="button"
              onClick={() => setSortBy("pulls")}
              className={cn(
                "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                sortBy === "pulls"
                  ? "bg-card text-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t("stats.phaseSortPulls")}
            </button>
          </div>

          <button
            type="button"
            onClick={() => setOnlyWithS((v) => !v)}
            className={cn(
              "inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-semibold transition-colors",
              onlyWithS
                ? "border-amber-500/60 bg-amber-500/12 text-amber-700 dark:text-amber-300"
                : "border-border bg-card text-muted-foreground hover:text-foreground",
            )}
          >
            <Sparkles className="h-3 w-3" />
            {t("stats.phaseOnlyS")}
          </button>
        </div>
      </div>

      {segments.length === 0 ? (
        <div className="mt-4 rounded-xl bg-muted/50 px-4 py-6 text-center text-xs text-muted-foreground">
          {t("stats.phaseEmpty")}
        </div>
      ) : (
        <div className="mt-4 space-y-3">
          {segments.map((seg) => {
            const title = resolveSegmentTitle(seg, bannerNames, itemNames);
            const spendPct = Math.max(4, Math.round((seg.total_pulls / maxPulls) * 100));
            const dateSpan = formatDateSpan(seg);

            return (
              <div
                key={seg.segment_id}
                className="rounded-xl border border-border bg-background/60 p-3.5 transition-colors hover:border-amber-500/40"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      {seg.version && (
                        <span className="rounded-md bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-bold text-amber-700 dark:text-amber-300 tabular-nums">
                          v{seg.version}
                        </span>
                      )}
                      {seg.is_monthly_fallback && (
                        <span className="rounded-md bg-muted px-1.5 py-0.5 text-[10px] font-semibold text-muted-foreground">
                          {t("stats.phaseMonthlyTag")}
                        </span>
                      )}
                      <span className="text-sm font-bold text-foreground">{title}</span>
                    </div>

                    {!seg.is_monthly_fallback && seg.banners.length > 0 && (
                      <div className="flex flex-wrap items-center gap-1.5">
                        {seg.banners.map((b) => {
                          const disp = resolveBannerRefDisplay(b, bannerNames, itemNames);
                          const isRerun = b.run_number > 1;
                          return (
                            <span
                              key={b.occurrence_id}
                              className={cn(
                                "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold",
                                isRerun
                                  ? "bg-violet-500/15 text-violet-700 dark:text-violet-300"
                                  : "bg-teal-500/15 text-teal-700 dark:text-teal-300",
                              )}
                            >
                              {disp.featuredName && <span>{disp.featuredName}</span>}
                              <span>
                                {isRerun
                                  ? t("stats.phaseRerun", { n: b.run_number })
                                  : t("stats.phaseDebut")}
                              </span>
                            </span>
                          );
                        })}
                        {dateSpan && (
                          <span className="text-[11px] text-muted-foreground tabular-nums">
                            {dateSpan}
                          </span>
                        )}
                      </div>
                    )}

                    {seg.is_monthly_fallback && dateSpan && (
                      <div className="text-[11px] text-muted-foreground tabular-nums">
                        {dateSpan}
                      </div>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 text-xs tabular-nums">
                    <span className="rounded-lg bg-muted px-2 py-1 font-bold text-foreground">
                      {t("stats.phasePullsCount", { n: seg.total_pulls })}
                    </span>
                    <span className="rounded-lg bg-amber-500/15 px-2 py-1 font-bold text-amber-700 dark:text-amber-300">
                      S {seg.s_count}
                    </span>
                    {seg.average_pulls_per_s !== undefined && (
                      <span className="rounded-lg bg-teal-500/12 px-2 py-1 font-semibold text-teal-700 dark:text-teal-300">
                        {t("stats.phaseAvgShort", { n: seg.average_pulls_per_s.toFixed(1) })}
                      </span>
                    )}
                    <span className="text-[11px] text-muted-foreground">
                      A {seg.a_count} · B {seg.b_count}
                      {seg.excluded_bonus_count > 0 ? ` · +${seg.excluded_bonus_count}` : ""}
                    </span>
                  </div>
                </div>

                {/* Proportional spend bar */}
                <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-muted">
                  <div
                    className={cn(
                      "h-full rounded-full transition-all",
                      seg.s_count > 0 ? "bg-amber-500" : "bg-muted-foreground/40",
                    )}
                    style={{ width: `${spendPct}%` }}
                  />
                </div>

                {/* S-Class hits within this segment */}
                {seg.five_star_hits.length > 0 && (
                  <div className="mt-3 flex flex-wrap gap-2">
                    {seg.five_star_hits.map((hit) => {
                      const name = itemNames[hit.item_id] || hit.raw_name || hit.item_id;
                      const rateBadge =
                        hit.is_rate_up === true
                          ? t("stats.rateUp")
                          : hit.is_rate_up === false
                            ? t("stats.offRate")
                            : null;
                      return (
                        <div
                          key={hit.record_id}
                          title={`${name} · ${hit.obtained_at}`}
                          className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-card px-2 py-1 text-xs"
                        >
                          <ItemAvatar
                            name={name}
                            rarity="S"
                            category={hit.category}
                            iconSrc={itemIcons[hit.item_id]}
                            size="sm"
                          />
                          <span className="font-semibold text-foreground">{name}</span>
                          <span
                            className={cn(
                              "rounded px-1.5 py-0.2 text-[10px] font-bold tabular-nums",
                              pityBadgeTone(hit.pity_used, hardPity, softStart),
                            )}
                          >
                            {hit.pity_used}
                          </span>
                          {rateBadge && (
                            <span
                              className={cn(
                                "rounded px-1 py-0.2 text-[10px] font-bold",
                                hit.is_rate_up
                                  ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                  : "bg-rose-500/15 text-rose-700 dark:text-rose-300",
                              )}
                            >
                              {rateBadge}
                            </span>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </Card>
  );
}
