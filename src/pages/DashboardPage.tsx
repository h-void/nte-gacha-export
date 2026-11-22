import { Share2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { PoolGroup } from "@/api/bridge";
import { BannerBreakdown } from "@/components/BannerBreakdown";
import { ItemAvatar } from "@/components/ItemAvatar";
import { ShareCardModal } from "@/components/ShareCardModal";
import { PityDistributionChart } from "@/components/charts/PityDistributionChart";
import { RarityPieChart } from "@/components/charts/RarityPieChart";
import { Button, Card } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

const POOLS: PoolGroup[] = [
  "limited_character",
  "standard_character",
  "arc_research",
  "mystery_box",
];

function hitCardTone(pityUsed: number, hardPity: number, softStart?: number): string {
  const hot = softStart ?? Math.round(hardPity * 0.75);
  const lucky = Math.max(10, Math.round(hardPity * 0.35));
  if (pityUsed <= lucky) {
    return "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300";
  }
  if (pityUsed < hot) {
    return "border-amber-500/35 bg-amber-500/10 text-amber-700 dark:text-amber-300";
  }
  return "border-rose-500/35 bg-rose-500/10 text-rose-700 dark:text-rose-300";
}

function pityPillTone(pityUsed: number, hardPity: number, softStart?: number): string {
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

export function DashboardPage() {
  const { t } = useTranslation();
  const {
    activePool,
    setActivePool,
    overview,
    theme,
    itemNames,
    bannerNames,
    itemIcons,
    profiles,
    activeProfileId,
  } = useAppStore();
  const [shareOpen, setShareOpen] = useState(false);

  const stats = overview?.pools[activePool];
  const activeProfile = profiles.find((p) => p.profile_id === activeProfileId) ??
    profiles[0] ?? {
      profile_id: activeProfileId,
      label: activeProfileId,
      timezone_offset: "+08:00",
    };

  const hardPity = stats?.rule.hard_pity_s ?? 90;
  const softStart = stats?.rule.soft_pity_start_s;
  const currentPity = stats?.current_pity_s ?? 0;
  const remainingPity = Math.max(0, hardPity - currentPity);
  const pityPct = Math.min(100, Math.round((currentPity / Math.max(1, hardPity)) * 100));
  const isHotPity = currentPity >= (softStart ?? Math.round(hardPity * 0.75));
  const sRatePct =
    stats && stats.total_pulls > 0
      ? ((stats.s_count / stats.total_pulls) * 100).toFixed(2)
      : "0.00";

  return (
    <div className="space-y-5">
      {/* Pool Selector Pills + Share Card Button */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap gap-2">
          {POOLS.map((pg) => {
            const pStats = overview?.pools[pg];
            const pulls = pStats?.total_pulls ?? 0;
            const pity = pStats?.current_pity_s ?? 0;
            const cap = pStats?.rule.hard_pity_s ?? 90;
            const selected = activePool === pg;

            return (
              <button
                key={pg}
                type="button"
                onClick={() => setActivePool(pg)}
                className={cn(
                  "inline-flex cursor-pointer items-center gap-2 rounded-xl border px-3.5 py-2 text-xs font-semibold transition-colors",
                  selected
                    ? "border-amber-500/70 bg-amber-500/12 text-amber-700 shadow-xs dark:border-amber-400/70 dark:text-amber-300"
                    : "border-border bg-card text-foreground hover:bg-accent/60",
                )}
              >
                <span>{t(`pools.${pg}`)}</span>
                <span className="rounded-md bg-muted px-1.5 py-0.5 text-[11px] font-bold text-foreground tabular-nums">
                  {pulls}
                </span>
                <span className="text-[11px] font-bold text-amber-600 dark:text-amber-400 tabular-nums">
                  {pity}/{cap}
                </span>
              </button>
            );
          })}
        </div>

        <Button
          size="sm"
          variant="outline"
          disabled={!overview}
          onClick={() => setShareOpen(true)}
          className="border-amber-500/40 text-amber-700 hover:bg-amber-500/10 dark:text-amber-300"
        >
          <Share2 className="h-3.5 w-3.5" />
          {t("share.button")}
        </Button>
      </div>

      {/* 4 KPI Cards */}
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <Card className="p-4">
          <div className="text-xs font-medium text-muted-foreground">{t("stats.totalPulls")}</div>
          <div className="mt-1.5 text-2xl font-bold text-foreground tabular-nums">
            {stats?.total_pulls ?? 0}
          </div>
          {stats && (activePool === "limited_character" || activePool === "standard_character") && (
            <div className="mt-1 text-[11px] text-muted-foreground tabular-nums">
              {t("stats.excludedBonus")}: {stats.excluded_bonus_count}
            </div>
          )}
        </Card>

        <Card className="p-4">
          <div className="text-xs font-medium text-muted-foreground">{t("stats.sCount")}</div>
          <div className="mt-1.5 text-2xl font-bold text-amber-600 dark:text-amber-400 tabular-nums">
            {stats?.s_count ?? 0}
          </div>
          <div className="mt-1 text-[11px] text-muted-foreground tabular-nums">
            {sRatePct}% · A {stats?.a_count ?? 0} · B {stats?.b_count ?? 0}
          </div>
        </Card>

        <Card className="p-4">
          <div className="text-xs font-medium text-muted-foreground">{t("stats.avgPerS")}</div>
          <div className="mt-1.5 text-2xl font-bold text-teal-600 dark:text-teal-400 tabular-nums">
            {stats?.average_pulls_per_s ? stats.average_pulls_per_s.toFixed(1) : "—"}
          </div>
          <div className="mt-1 text-[11px] text-muted-foreground tabular-nums">
            {t("stats.currentPity")}: {currentPity} / {hardPity}
          </div>
        </Card>

        <Card className="p-4">
          {activePool === "arc_research" ? (
            <>
              <div className="text-xs font-medium text-muted-foreground">
                {t("stats.winRate25")}
              </div>
              <div className="mt-1.5 text-2xl font-bold text-emerald-600 dark:text-emerald-400 tabular-nums">
                {stats?.featured_win_rate !== undefined
                  ? `${stats.featured_win_rate.toFixed(1)}%`
                  : "—"}
              </div>
              <div className="mt-1 text-[11px] text-muted-foreground">
                {t("stats.guaranteedNext")}:{" "}
                <strong className="text-foreground">
                  {stats?.next_s_guaranteed_up ? t("stats.yes") : t("stats.no")}
                </strong>
              </div>
            </>
          ) : (
            <>
              <div className="text-xs font-medium text-muted-foreground">
                {t("stats.rollPoints")}
              </div>
              <div className="mt-1.5 text-2xl font-bold text-violet-600 dark:text-violet-400 tabular-nums">
                {stats?.total_roll_points ?? 0}
              </div>
              <div className="mt-1 text-[11px] text-muted-foreground tabular-nums">
                {t("stats.remainingPity", { n: remainingPity })}
              </div>
            </>
          )}
        </Card>
      </div>

      {/* Active Pool Pity & Official Avatar S-Class Timeline */}
      <Card className="p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-base font-bold text-foreground">{t(`pools.${activePool}`)}</h3>
            {activePool === "arc_research" && stats?.next_s_guaranteed_up && (
              <span className="rounded-full bg-amber-500/15 px-2.5 py-0.5 text-xs font-bold text-amber-700 dark:text-amber-300">
                {t("stats.guaranteedNext")}
              </span>
            )}
          </div>
          {stats?.earliest_time && stats?.latest_time && (
            <span className="text-xs text-muted-foreground tabular-nums">
              {stats.earliest_time.slice(0, 10)} ~ {stats.latest_time.slice(0, 10)}
            </span>
          )}
        </div>

        {/* S-Class Pity Progress Bar */}
        <div className="mt-4 rounded-xl bg-muted/65 p-3.5">
          <div className="flex items-center justify-between text-xs">
            <span className="font-semibold text-foreground">{t("stats.currentPity")}</span>
            <span
              className={cn(
                "font-bold tabular-nums",
                isHotPity
                  ? "text-rose-600 dark:text-rose-400"
                  : "text-amber-600 dark:text-amber-400",
              )}
            >
              {currentPity} / {hardPity}
            </span>
          </div>
          <div className="mt-2 h-2.5 w-full overflow-hidden rounded-full bg-border">
            <div
              className={cn(
                "h-full rounded-full transition-all duration-300",
                isHotPity ? "bg-rose-500" : "bg-amber-500",
              )}
              style={{ width: `${pityPct}%` }}
            />
          </div>
          <div className="mt-1.5 text-[11px] text-muted-foreground tabular-nums">
            {t("stats.remainingPity", { n: remainingPity })}
          </div>
        </div>

        {/* S-Class Pull Timeline with Official Avatars */}
        <div className="mt-4">
          <div className="mb-2.5 text-xs font-semibold text-muted-foreground">
            {t("stats.sHistory")} ({stats?.five_star_hits.length ?? 0})
          </div>
          {stats && stats.five_star_hits.length > 0 ? (
            <div className="flex flex-wrap gap-2.5">
              {stats.five_star_hits.map((hit) => {
                const displayName = itemNames[hit.item_id] || hit.raw_name || hit.item_id;
                const badgeText =
                  hit.is_rate_up === true
                    ? t("stats.rateUp")
                    : hit.is_rate_up === false
                      ? t("stats.offRate")
                      : null;

                return (
                  <div
                    key={hit.record_id}
                    title={`${displayName} · ${hit.obtained_at}`}
                    className={cn(
                      "inline-flex items-center gap-2.5 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition-shadow hover:shadow-xs",
                      hitCardTone(hit.pity_used, hardPity, softStart),
                    )}
                  >
                    <ItemAvatar
                      name={displayName}
                      rarity="S"
                      category={hit.category}
                      iconSrc={itemIcons[hit.item_id]}
                      size="md"
                    />
                    <div className="flex flex-col leading-tight">
                      <div className="flex items-center gap-1.5">
                        <span className="font-semibold text-foreground">{displayName}</span>
                        {badgeText && (
                          <span
                            className={cn(
                              "rounded px-1.5 py-0.5 text-[10px] font-bold",
                              hit.is_rate_up
                                ? "bg-emerald-500/15 text-emerald-700 dark:bg-emerald-400/20 dark:text-emerald-200"
                                : "bg-rose-500/15 text-rose-700 dark:bg-rose-400/20 dark:text-rose-200",
                            )}
                          >
                            {badgeText}
                          </span>
                        )}
                      </div>
                      <div className="mt-1 flex items-center gap-1.5 text-[11px] tabular-nums">
                        <span
                          className={cn(
                            "rounded-md px-1.5 py-0.2 font-bold",
                            pityPillTone(hit.pity_used, hardPity, softStart),
                          )}
                        >
                          {hit.pity_used}
                        </span>
                        <span className="text-[10px] text-muted-foreground">
                          {hit.obtained_at.slice(5, 10)}
                        </span>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="rounded-xl bg-muted/50 px-4 py-6 text-center text-xs text-muted-foreground">
              {t("stats.noData")}
            </div>
          )}
        </div>
      </Card>

      {/* Dual ECharts 6 Visualizations */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card className="p-5">
          <h3 className="mb-2 text-xs font-semibold text-muted-foreground">
            {t("stats.rarityBreakdown")}
          </h3>
          {stats && stats.total_pulls > 0 ? (
            <RarityPieChart
              sCount={stats.s_count}
              aCount={stats.a_count}
              bCount={stats.b_count}
              dark={theme === "dark"}
            />
          ) : (
            <div className="flex h-56 items-center justify-center text-center text-xs text-muted-foreground">
              {t("stats.noData")}
            </div>
          )}
        </Card>

        <Card className="p-5">
          <h3 className="mb-2 text-xs font-semibold text-muted-foreground">
            {t("stats.pityDistribution")}
          </h3>
          {stats && stats.five_star_hits.length > 0 ? (
            <PityDistributionChart
              hits={stats.five_star_hits}
              hardPity={hardPity}
              softPityStart={softStart}
              dark={theme === "dark"}
              itemNames={itemNames}
            />
          ) : (
            <div className="flex h-56 items-center justify-center text-center text-xs text-muted-foreground">
              {t("stats.noData")}
            </div>
          )}
        </Card>
      </div>

      {/* Banner / Rerun Phase & Monthly Breakdown */}
      {stats && (
        <BannerBreakdown
          stats={stats}
          bannerNames={bannerNames}
          itemNames={itemNames}
          itemIcons={itemIcons}
        />
      )}

      {/* Shareable Long-Image Modal */}
      {shareOpen && overview && (
        <ShareCardModal
          profile={activeProfile}
          overview={overview}
          activePool={activePool}
          initialTheme={theme}
          itemNames={itemNames}
          bannerNames={bannerNames}
          itemIcons={itemIcons}
          onClose={() => setShareOpen(false)}
        />
      )}
    </div>
  );
}
