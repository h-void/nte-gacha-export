import type { TFunction } from "i18next";
import type { PoolGroup, PoolStats, ProfileMeta, ProfileOverview } from "@/api/bridge";
import appIconUrl from "@/assets/app-icon.png";
import { buildPityBuckets, maskUid, resolveSegmentTitle } from "@/lib/analytics";
import type { ThemeMode } from "@/stores/useAppStore";

export type ShareScope = "pool" | "overview";

export interface ShareCardOptions {
  profile: ProfileMeta;
  overview: ProfileOverview;
  activePool: PoolGroup;
  scope: ShareScope;
  theme: ThemeMode;
  maskUidDigits: boolean;
  includePhases: boolean;
  itemNames: Record<string, string>;
  bannerNames: Record<string, string>;
  itemIcons: Record<string, string>;
  t: TFunction;
}

interface Palette {
  bgTop: string;
  bgBottom: string;
  card: string;
  cardAlt: string;
  border: string;
  ink: string;
  muted: string;
  amber: string;
  amberSoft: string;
  teal: string;
  emerald: string;
  emeraldSoft: string;
  rose: string;
  roseSoft: string;
  violet: string;
}

const POOL_ORDER: PoolGroup[] = [
  "limited_character",
  "standard_character",
  "arc_research",
  "mystery_box",
];

function getPalette(theme: ThemeMode): Palette {
  if (theme === "dark") {
    return {
      bgTop: "#0b101d",
      bgBottom: "#11192c",
      card: "#151f33",
      cardAlt: "#1c2840",
      border: "#283755",
      ink: "#f3f6fc",
      muted: "#95a4c0",
      amber: "#f59e0b",
      amberSoft: "rgba(245, 158, 11, 0.16)",
      teal: "#2dd4bf",
      emerald: "#34d399",
      emeraldSoft: "rgba(52, 211, 153, 0.16)",
      rose: "#fb7185",
      roseSoft: "rgba(251, 113, 133, 0.16)",
      violet: "#a78bfa",
    };
  }
  return {
    bgTop: "#faf8f3",
    bgBottom: "#f1ece0",
    card: "#ffffff",
    cardAlt: "#f6f3ea",
    border: "#e2dccd",
    ink: "#181d29",
    muted: "#5f677a",
    amber: "#d97706",
    amberSoft: "rgba(217, 119, 6, 0.13)",
    teal: "#0d9488",
    emerald: "#059669",
    emeraldSoft: "rgba(5, 150, 105, 0.12)",
    rose: "#e11d48",
    roseSoft: "rgba(225, 29, 72, 0.12)",
    violet: "#7c3aed",
  };
}

function loadImage(src: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.addEventListener("load", () => resolve(img), { once: true });
    img.addEventListener("error", () => resolve(null), { once: true });
    img.src = src;
  });
}

function drawRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  const radius = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.arcTo(x + w, y, x + w, y + h, radius);
  ctx.arcTo(x + w, y + h, x, y + h, radius);
  ctx.arcTo(x, y + h, x, y, radius);
  ctx.arcTo(x, y, x + w, y, radius);
  ctx.closePath();
}

function truncateText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (ctx.measureText(text).width <= maxWidth) return text;
  let cut = text.length;
  while (cut > 1 && ctx.measureText(`${text.slice(0, cut)}…`).width > maxWidth) {
    cut -= 1;
  }
  return `${text.slice(0, cut)}…`;
}

function pityColor(
  pityUsed: number,
  hardPity: number,
  softStart: number | undefined,
  p: Palette,
): string {
  const hot = softStart ?? Math.round(hardPity * 0.75);
  const lucky = Math.max(10, Math.round(hardPity * 0.35));
  if (pityUsed <= lucky) return p.emerald;
  if (pityUsed < hot) return p.amber;
  return p.rose;
}

function luckBadge(avg: number | undefined, hardPity: number, t: TFunction, p: Palette) {
  if (avg === undefined) return null;
  const ratio = avg / Math.max(1, hardPity);
  if (ratio <= 0.45) return { text: t("share.luckBlessed"), color: p.emerald, bg: p.emeraldSoft };
  if (ratio <= 0.62) return { text: t("share.luckLucky"), color: p.teal, bg: p.emeraldSoft };
  if (ratio <= 0.76) return { text: t("share.luckAverage"), color: p.amber, bg: p.amberSoft };
  return { text: t("share.luckRough"), color: p.rose, bg: p.roseSoft };
}

function drawAvatarTile(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  size: number,
  img: HTMLImageElement | null,
  fallbackChar: string,
  borderColor: string,
  p: Palette,
) {
  ctx.save();
  drawRoundedRect(ctx, x, y, size, size, 12);
  ctx.fillStyle = p.cardAlt;
  ctx.fill();
  ctx.clip();
  if (img && img.naturalWidth > 0 && img.naturalHeight > 0) {
    const scale = Math.max(size / img.naturalWidth, size / img.naturalHeight);
    const dw = img.naturalWidth * scale;
    const dh = img.naturalHeight * scale;
    ctx.drawImage(img, x + (size - dw) / 2, y + (size - dh) / 2, dw, dh);
  } else {
    ctx.fillStyle = p.amber;
    ctx.font = `700 ${Math.round(size * 0.42)}px "Inter", "PingFang SC", "Microsoft YaHei", sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(fallbackChar, x + size / 2, y + size / 2 + 1);
  }
  ctx.restore();

  drawRoundedRect(ctx, x, y, size, size, 12);
  ctx.strokeStyle = borderColor;
  ctx.lineWidth = 1.5;
  ctx.stroke();
}

export async function renderShareCardPng(opts: ShareCardOptions): Promise<string> {
  const {
    profile,
    overview,
    activePool,
    scope,
    theme,
    maskUidDigits,
    includePhases,
    itemNames,
    bannerNames,
    itemIcons,
    t,
  } = opts;

  const p = getPalette(theme);
  const width = 960;
  const pad = 32;
  const contentW = width - pad * 2;
  const scale = 2;
  const fontBase = '"Inter", "PingFang SC", "Microsoft YaHei", "Hiragino Sans", sans-serif';

  const activeStats = overview.pools[activePool];
  const poolsToShow: PoolStats[] =
    scope === "overview"
      ? POOL_ORDER.map((pg) => overview.pools[pg]).filter((s) => s.total_pulls > 0)
      : [activeStats];

  const effectivePools = poolsToShow.length > 0 ? poolsToShow : [activeStats];

  const phaseList =
    scope === "pool" && includePhases
      ? (activeStats.banner_segments.some((s) => !s.is_monthly_fallback)
          ? activeStats.banner_segments
          : activeStats.monthly_segments
        ).slice(0, 6)
      : [];

  // Preload app icon + all S-Class item portraits
  const iconIds = new Set<string>();
  for (const pool of effectivePools) {
    for (const hit of pool.five_star_hits.slice(0, scope === "pool" ? 24 : 8)) {
      iconIds.add(hit.item_id);
    }
  }
  const [appIconImg, loadedEntries] = await Promise.all([
    loadImage(appIconUrl),
    Promise.all(
      [...iconIds].map(async (id) => {
        const src = itemIcons[id];
        if (!src) return [id, null] as const;
        return [id, await loadImage(src)] as const;
      }),
    ),
  ]);
  const iconImages = new Map<string, HTMLImageElement | null>(loadedEntries);

  // Measure dynamic height cleanly
  const headerH = 98;
  const kpiH = 96;
  const footerH = 44;
  let bodyH = 0;

  if (scope === "pool") {
    const shownHits = activeStats.five_star_hits.slice(0, 24);
    const cols = 4;
    const hitRows = shownHits.length > 0 ? Math.ceil(shownHits.length / cols) : 1;
    const hitsBlockH = 54 + hitRows * 64 + 12;
    const chartBlockH = activeStats.five_star_hits.length > 0 ? 228 : 0;
    const phasesBlockH = phaseList.length > 0 ? 52 + phaseList.length * 46 + 16 : 0;
    bodyH =
      kpiH +
      16 +
      76 + // pity progress card
      16 +
      hitsBlockH +
      (chartBlockH > 0 ? 16 + chartBlockH : 0) +
      (phasesBlockH > 0 ? 16 + phasesBlockH : 0);
  } else {
    bodyH = kpiH + 16 + effectivePools.length * 144 + Math.max(0, effectivePools.length - 1) * 14;
  }

  const totalH = pad + headerH + 20 + bodyH + 20 + footerH + pad;
  const canvas = document.createElement("canvas");
  canvas.width = width * scale;
  canvas.height = totalH * scale;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    throw new Error("Canvas 2D context unavailable");
  }
  ctx.scale(scale, scale);

  // Background gradient
  const grad = ctx.createLinearGradient(0, 0, 0, totalH);
  grad.addColorStop(0, p.bgTop);
  grad.addColorStop(1, p.bgBottom);
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, width, totalH);

  // Subtle decorative glow in top-right
  const glow = ctx.createRadialGradient(width - 120, 60, 10, width - 120, 60, 260);
  glow.addColorStop(0, theme === "dark" ? "rgba(245, 158, 11, 0.14)" : "rgba(217, 119, 6, 0.09)");
  glow.addColorStop(1, "rgba(245, 158, 11, 0)");
  ctx.fillStyle = glow;
  ctx.fillRect(0, 0, width, 320);

  let y = pad;

  // === Header Card ===
  drawRoundedRect(ctx, pad, y, contentW, headerH, 18);
  ctx.fillStyle = p.card;
  ctx.fill();
  ctx.strokeStyle = p.border;
  ctx.lineWidth = 1;
  ctx.stroke();

  drawAvatarTile(ctx, pad + 18, y + 19, 60, appIconImg, "N", p.amber, p);

  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = p.ink;
  ctx.font = `700 22px ${fontBase}`;
  const heading =
    scope === "pool"
      ? `${t("app.title")} · ${t(`pools.${activePool}`)}`
      : `${t("app.title")} · ${t("share.allPoolsSummary")}`;
  ctx.fillText(truncateText(ctx, heading, contentW - 260), pad + 94, y + 46);

  const uidDisplay = profile.uid
    ? `UID ${maskUidDigits ? maskUid(profile.uid) : profile.uid}`
    : profile.label;
  const metaParts = [profile.label];
  if (profile.uid) metaParts.push(uidDisplay);
  if (profile.region) metaParts.push(profile.region);
  const dateRange =
    scope === "pool" && activeStats.earliest_time && activeStats.latest_time
      ? `${activeStats.earliest_time.slice(0, 10)} ~ ${activeStats.latest_time.slice(0, 10)}`
      : new Date().toISOString().slice(0, 10);
  metaParts.push(dateRange);

  ctx.fillStyle = p.muted;
  ctx.font = `500 13px ${fontBase}`;
  ctx.fillText(truncateText(ctx, metaParts.join("  ·  "), contentW - 260), pad + 94, y + 72);

  // Luck badge on top right
  const badge =
    scope === "pool"
      ? luckBadge(activeStats.average_pulls_per_s, activeStats.rule.hard_pity_s, t, p)
      : luckBadge(
          overview.total_s_count > 0 ? overview.total_pulls / overview.total_s_count : undefined,
          90,
          t,
          p,
        );
  if (badge) {
    ctx.font = `700 13px ${fontBase}`;
    const bw = Math.max(88, ctx.measureText(badge.text).width + 28);
    drawRoundedRect(ctx, pad + contentW - bw - 18, y + 31, bw, 36, 18);
    ctx.fillStyle = badge.bg;
    ctx.fill();
    ctx.strokeStyle = badge.color;
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.fillStyle = badge.color;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(badge.text, pad + contentW - bw / 2 - 18, y + 49);
  }

  y += headerH + 20;

  // === KPI Row ===
  const kpis =
    scope === "pool"
      ? [
          {
            label: t("stats.totalPulls"),
            value: String(activeStats.total_pulls),
            sub:
              activeStats.excluded_bonus_count > 0
                ? `+${activeStats.excluded_bonus_count}`
                : `A ${activeStats.a_count} · B ${activeStats.b_count}`,
            color: p.ink,
          },
          {
            label: t("stats.sCount"),
            value: String(activeStats.s_count),
            sub:
              activeStats.total_pulls > 0
                ? `${((activeStats.s_count / activeStats.total_pulls) * 100).toFixed(2)}%`
                : "0.00%",
            color: p.amber,
          },
          {
            label: t("stats.avgPerS"),
            value:
              activeStats.average_pulls_per_s !== undefined
                ? activeStats.average_pulls_per_s.toFixed(1)
                : "—",
            sub: `${t("stats.currentPity")} ${activeStats.current_pity_s}/${activeStats.rule.hard_pity_s}`,
            color: p.teal,
          },
          activePool === "arc_research"
            ? {
                label: t("stats.winRate25"),
                value:
                  activeStats.featured_win_rate !== undefined
                    ? `${activeStats.featured_win_rate.toFixed(1)}%`
                    : "—",
                sub: `${t("stats.guaranteedNext")}: ${activeStats.next_s_guaranteed_up ? t("stats.yes") : t("stats.no")}`,
                color: p.emerald,
              }
            : {
                label: t("stats.rollPoints"),
                value: String(activeStats.total_roll_points),
                sub: t("stats.remainingPity", {
                  n: Math.max(0, activeStats.rule.hard_pity_s - activeStats.current_pity_s),
                }),
                color: p.violet,
              },
        ]
      : [
          {
            label: t("stats.totalPulls"),
            value: String(overview.total_pulls),
            sub: `${effectivePools.length} pools`,
            color: p.ink,
          },
          {
            label: t("stats.sCount"),
            value: String(overview.total_s_count),
            sub:
              overview.total_pulls > 0
                ? `${((overview.total_s_count / overview.total_pulls) * 100).toFixed(2)}%`
                : "0.00%",
            color: p.amber,
          },
          {
            label: t("pools.limited_character"),
            value: `${overview.pools.limited_character.total_pulls}`,
            sub: `S ${overview.pools.limited_character.s_count} · ${overview.pools.limited_character.current_pity_s}/90`,
            color: p.teal,
          },
          {
            label: t("pools.arc_research"),
            value: `${overview.pools.arc_research.total_pulls}`,
            sub: `S ${overview.pools.arc_research.s_count} · ${overview.pools.arc_research.current_pity_s}/60`,
            color: p.violet,
          },
        ];

  const gap = 14;
  const kpiW = (contentW - gap * 3) / 4;
  kpis.forEach((k, idx) => {
    const kx = pad + idx * (kpiW + gap);
    drawRoundedRect(ctx, kx, y, kpiW, kpiH, 14);
    ctx.fillStyle = p.card;
    ctx.fill();
    ctx.strokeStyle = p.border;
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    ctx.fillStyle = p.muted;
    ctx.font = `600 12px ${fontBase}`;
    ctx.fillText(truncateText(ctx, k.label, kpiW - 28), kx + 16, y + 26);

    ctx.fillStyle = k.color;
    ctx.font = `700 28px ${fontBase}`;
    ctx.fillText(k.value, kx + 16, y + 60);

    ctx.fillStyle = p.muted;
    ctx.font = `500 11px ${fontBase}`;
    ctx.fillText(truncateText(ctx, k.sub, kpiW - 28), kx + 16, y + 81);
  });

  y += kpiH + 16;

  if (scope === "pool") {
    // === Current Pity Progress Bar ===
    const hardPity = activeStats.rule.hard_pity_s;
    const softStart = activeStats.rule.soft_pity_start_s;
    const curPity = activeStats.current_pity_s;
    const pct = Math.min(1, curPity / Math.max(1, hardPity));
    const hot = curPity >= (softStart ?? Math.round(hardPity * 0.75));

    drawRoundedRect(ctx, pad, y, contentW, 76, 14);
    ctx.fillStyle = p.card;
    ctx.fill();
    ctx.strokeStyle = p.border;
    ctx.stroke();

    ctx.textAlign = "left";
    ctx.fillStyle = p.ink;
    ctx.font = `700 13px ${fontBase}`;
    ctx.fillText(t("stats.currentPity"), pad + 18, y + 28);

    ctx.textAlign = "right";
    ctx.fillStyle = hot ? p.rose : p.amber;
    ctx.font = `700 14px ${fontBase}`;
    ctx.fillText(`${curPity} / ${hardPity}`, pad + contentW - 18, y + 28);

    const barX = pad + 18;
    const barY = y + 42;
    const barW = contentW - 36;
    drawRoundedRect(ctx, barX, barY, barW, 12, 6);
    ctx.fillStyle = p.cardAlt;
    ctx.fill();
    if (pct > 0) {
      drawRoundedRect(ctx, barX, barY, Math.max(12, barW * pct), 12, 6);
      ctx.fillStyle = hot ? p.rose : p.amber;
      ctx.fill();
    }

    y += 76 + 16;

    // === S-Class Pull Timeline Grid ===
    const shownHits = activeStats.five_star_hits.slice(0, 24);
    const cols = 4;
    const hitRows = shownHits.length > 0 ? Math.ceil(shownHits.length / cols) : 1;
    const hitsBlockH = 54 + hitRows * 64 + 12;

    drawRoundedRect(ctx, pad, y, contentW, hitsBlockH, 16);
    ctx.fillStyle = p.card;
    ctx.fill();
    ctx.strokeStyle = p.border;
    ctx.stroke();

    ctx.textAlign = "left";
    ctx.fillStyle = p.ink;
    ctx.font = `700 14px ${fontBase}`;
    ctx.fillText(`${t("stats.sHistory")} (${activeStats.five_star_hits.length})`, pad + 18, y + 32);

    if (shownHits.length === 0) {
      ctx.fillStyle = p.muted;
      ctx.font = `500 13px ${fontBase}`;
      ctx.fillText(t("stats.noData"), pad + 18, y + 72);
    } else {
      const cellGap = 10;
      const cellW = (contentW - 36 - cellGap * (cols - 1)) / cols;
      shownHits.forEach((hit, i) => {
        const col = i % cols;
        const row = Math.floor(i / cols);
        const cx = pad + 18 + col * (cellW + cellGap);
        const cy = y + 48 + row * 64;
        const accent = pityColor(hit.pity_used, hardPity, softStart, p);
        const name = itemNames[hit.item_id] || hit.raw_name || hit.item_id;

        drawRoundedRect(ctx, cx, cy, cellW, 54, 12);
        ctx.fillStyle = p.cardAlt;
        ctx.fill();
        ctx.strokeStyle = p.border;
        ctx.lineWidth = 1;
        ctx.stroke();

        drawAvatarTile(
          ctx,
          cx + 7,
          cy + 7,
          40,
          iconImages.get(hit.item_id) ?? null,
          name.slice(0, 1),
          accent,
          p,
        );

        ctx.textAlign = "left";
        ctx.fillStyle = p.ink;
        ctx.font = `600 12px ${fontBase}`;
        ctx.fillText(truncateText(ctx, name, cellW - 102), cx + 55, cy + 24);

        ctx.fillStyle = p.muted;
        ctx.font = `500 10px ${fontBase}`;
        const sub =
          hit.is_rate_up === true
            ? `${hit.obtained_at.slice(5, 10)} · UP`
            : hit.is_rate_up === false
              ? `${hit.obtained_at.slice(5, 10)} · Off`
              : hit.obtained_at.slice(5, 10);
        ctx.fillText(sub, cx + 55, cy + 41);

        // Pity pill on right
        ctx.textAlign = "right";
        ctx.fillStyle = accent;
        ctx.font = `700 15px ${fontBase}`;
        ctx.fillText(String(hit.pity_used), cx + cellW - 10, cy + 33);
      });
    }

    y += hitsBlockH + 16;

    // === Pity Distribution Bar Chart ===
    if (activeStats.five_star_hits.length > 0) {
      const chartBlockH = 228;
      drawRoundedRect(ctx, pad, y, contentW, chartBlockH, 16);
      ctx.fillStyle = p.card;
      ctx.fill();
      ctx.strokeStyle = p.border;
      ctx.stroke();

      ctx.textAlign = "left";
      ctx.fillStyle = p.ink;
      ctx.font = `700 14px ${fontBase}`;
      ctx.fillText(t("share.pityChartTitle"), pad + 18, y + 32);

      const { buckets } = buildPityBuckets(activeStats.five_star_hits, hardPity);
      const maxCount = Math.max(1, ...buckets.map((b) => b.count));
      const hotThreshold = softStart ?? Math.round(hardPity * 0.75);
      const luckyThreshold = Math.max(10, Math.round(hardPity * 0.35));

      const plotX = pad + 32;
      const plotY = y + 56;
      const plotW = contentW - 64;
      const plotH = 126;

      // Baseline
      ctx.strokeStyle = p.border;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(plotX, plotY + plotH);
      ctx.lineTo(plotX + plotW, plotY + plotH);
      ctx.stroke();

      const slotW = plotW / Math.max(1, buckets.length);
      const colBarW = Math.min(44, slotW * 0.56);

      buckets.forEach((b, idx) => {
        const bx = plotX + idx * slotW + (slotW - colBarW) / 2;
        const bh = b.count > 0 ? Math.max(6, (b.count / maxCount) * (plotH - 16)) : 0;
        const by = plotY + plotH - bh;
        const color =
          b.min >= hotThreshold ? p.rose : b.max <= luckyThreshold ? p.emerald : p.amber;

        if (bh > 0) {
          drawRoundedRect(ctx, bx, by, colBarW, bh, 6);
          ctx.fillStyle = color;
          ctx.fill();

          ctx.textAlign = "center";
          ctx.fillStyle = p.ink;
          ctx.font = `700 11px ${fontBase}`;
          ctx.fillText(String(b.count), bx + colBarW / 2, by - 5);
        }

        ctx.textAlign = "center";
        ctx.fillStyle = p.muted;
        ctx.font = `500 11px ${fontBase}`;
        ctx.fillText(b.label, bx + colBarW / 2, plotY + plotH + 18);
      });

      y += chartBlockH + 16;
    }

    // === Recent Banner Phases ===
    if (phaseList.length > 0) {
      const phasesBlockH = 52 + phaseList.length * 46 + 16;
      drawRoundedRect(ctx, pad, y, contentW, phasesBlockH, 16);
      ctx.fillStyle = p.card;
      ctx.fill();
      ctx.strokeStyle = p.border;
      ctx.stroke();

      ctx.textAlign = "left";
      ctx.fillStyle = p.ink;
      ctx.font = `700 14px ${fontBase}`;
      ctx.fillText(t("share.recentPhases"), pad + 18, y + 32);

      const maxPhasePulls = Math.max(1, ...phaseList.map((s) => s.total_pulls));
      phaseList.forEach((seg, idx) => {
        const ry = y + 50 + idx * 46;
        const title = resolveSegmentTitle(seg, bannerNames, itemNames);
        const prefix = seg.version ? `[v${seg.version}] ` : "";

        drawRoundedRect(ctx, pad + 18, ry, contentW - 36, 38, 10);
        ctx.fillStyle = p.cardAlt;
        ctx.fill();

        const barRatio = seg.total_pulls / maxPhasePulls;
        if (barRatio > 0) {
          drawRoundedRect(ctx, pad + 18, ry, Math.max(14, (contentW - 36) * barRatio), 38, 10);
          ctx.fillStyle = p.amberSoft;
          ctx.fill();
        }

        ctx.textAlign = "left";
        ctx.fillStyle = p.ink;
        ctx.font = `600 12px ${fontBase}`;
        ctx.fillText(truncateText(ctx, `${prefix}${title}`, contentW - 280), pad + 32, ry + 23);

        ctx.textAlign = "right";
        ctx.fillStyle = p.ink;
        ctx.font = `700 12px ${fontBase}`;
        const avgStr =
          seg.average_pulls_per_s !== undefined
            ? ` · ${t("stats.phaseAvgShort", { n: seg.average_pulls_per_s.toFixed(1) })}`
            : "";
        ctx.fillText(
          `${t("stats.phasePullsCount", { n: seg.total_pulls })} · S ${seg.s_count}${avgStr}`,
          pad + contentW - 32,
          ry + 23,
        );
      });

      y += phasesBlockH + 16;
    }
  } else {
    // === Overview Mode: All active pools ===
    for (const pool of effectivePools) {
      drawRoundedRect(ctx, pad, y, contentW, 144, 16);
      ctx.fillStyle = p.card;
      ctx.fill();
      ctx.strokeStyle = p.border;
      ctx.stroke();

      ctx.textAlign = "left";
      ctx.fillStyle = p.ink;
      ctx.font = `700 15px ${fontBase}`;
      ctx.fillText(t(`pools.${pool.pool_group}`), pad + 20, y + 32);

      const avgTxt =
        pool.average_pulls_per_s !== undefined ? pool.average_pulls_per_s.toFixed(1) : "—";
      ctx.textAlign = "right";
      ctx.fillStyle = p.muted;
      ctx.font = `600 12px ${fontBase}`;
      ctx.fillText(
        `${t("stats.phasePullsCount", { n: pool.total_pulls })}  ·  S ${pool.s_count}  ·  ${t("stats.phaseAvgShort", { n: avgTxt })}  ·  ${t("stats.currentPity")} ${pool.current_pity_s}/${pool.rule.hard_pity_s}`,
        pad + contentW - 20,
        y + 32,
      );

      const previewHits = pool.five_star_hits.slice(0, 8);
      if (previewHits.length === 0) {
        ctx.textAlign = "left";
        ctx.fillStyle = p.muted;
        ctx.font = `500 12px ${fontBase}`;
        ctx.fillText("—", pad + 20, y + 86);
      } else {
        previewHits.forEach((hit, idx) => {
          const hx = pad + 20 + idx * 108;
          const hy = y + 50;
          const name = itemNames[hit.item_id] || hit.raw_name || hit.item_id;
          const accent = pityColor(
            hit.pity_used,
            pool.rule.hard_pity_s,
            pool.rule.soft_pity_start_s,
            p,
          );
          drawAvatarTile(
            ctx,
            hx,
            hy,
            52,
            iconImages.get(hit.item_id) ?? null,
            name.slice(0, 1),
            accent,
            p,
          );
          ctx.textAlign = "left";
          ctx.fillStyle = p.ink;
          ctx.font = `600 11px ${fontBase}`;
          ctx.fillText(truncateText(ctx, name, 98), hx, hy + 68);
          ctx.fillStyle = accent;
          ctx.font = `700 11px ${fontBase}`;
          ctx.fillText(`${hit.pity_used}`, hx, hy + 83);
        });
      }

      y += 144 + 14;
    }
  }

  // === Footer ===
  const footerY = totalH - pad - 14;
  ctx.textAlign = "left";
  ctx.fillStyle = p.muted;
  ctx.font = `500 11px ${fontBase}`;
  ctx.fillText(t("share.footerNote"), pad + 4, footerY);

  ctx.textAlign = "right";
  ctx.fillText(
    new Date().toISOString().slice(0, 16).replace("T", " ") + " UTC",
    width - pad - 4,
    footerY,
  );

  return canvas.toDataURL("image/png");
}
