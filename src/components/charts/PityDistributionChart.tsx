import { BarChart } from "echarts/charts";
import { GridComponent, MarkLineComponent, TooltipComponent } from "echarts/components";
import * as echarts from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { FiveStarHit } from "@/api/bridge";
import {
  buildPityBuckets,
  computePitySummary,
  defaultStepForHardPity,
  fineStepForHardPity,
} from "@/lib/analytics";
import { cn } from "@/lib/utils";

echarts.use([BarChart, GridComponent, MarkLineComponent, TooltipComponent, CanvasRenderer]);

interface PityDistributionChartProps {
  hits: FiveStarHit[];
  hardPity: number;
  softPityStart?: number;
  dark: boolean;
  itemNames: Record<string, string>;
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

export function PityDistributionChart({
  hits,
  hardPity,
  softPityStart,
  dark,
  itemNames,
}: PityDistributionChartProps) {
  const { t } = useTranslation();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [fineMode, setFineMode] = useState(false);

  const stdStep = defaultStepForHardPity(hardPity);
  const fineStep = fineStepForHardPity(hardPity);
  const activeStep = fineMode ? fineStep : stdStep;

  const { buckets, hitsByBucket } = useMemo(
    () => buildPityBuckets(hits, hardPity, activeStep),
    [hits, hardPity, activeStep],
  );
  const summary = useMemo(() => computePitySummary(hits), [hits]);
  const hotThreshold = softPityStart ?? Math.round(hardPity * 0.75);
  const luckyThreshold = Math.max(10, Math.round(hardPity * 0.35));
  const totalHits = hits.length;

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return undefined;
    const chart = echarts.init(el);
    const textColor = dark ? "#9aa5bc" : "#5a6070";
    const splitColor = dark ? "#283247" : "#e2dfd6";

    const softBucketIdx =
      softPityStart !== undefined
        ? buckets.findIndex((b) => softPityStart >= b.min && softPityStart <= b.max)
        : -1;

    chart.setOption({
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
        backgroundColor: dark ? "rgba(18, 24, 38, 0.96)" : "rgba(255, 255, 255, 0.96)",
        borderColor: dark ? "#2a344a" : "#e2dfd6",
        textStyle: { color: dark ? "#f2f4f8" : "#181b22", fontSize: 12 },
        formatter: (params: unknown) => {
          const first: unknown = Array.isArray(params) ? params[0] : params;
          if (!first || typeof first !== "object" || !("dataIndex" in first)) return "";
          const rawIdx = (first as { dataIndex?: unknown }).dataIndex;
          if (typeof rawIdx !== "number") return "";
          const bucket = buckets[rawIdx];
          if (!bucket) return "";
          const pct = totalHits > 0 ? ((bucket.count / totalHits) * 100).toFixed(1) : "0.0";
          const bucketHits = hitsByBucket[rawIdx] ?? [];
          const preview = bucketHits
            .slice(0, 6)
            .map((h) => {
              const name = itemNames[h.item_id] || h.raw_name || h.item_id;
              return `${escapeHtml(name)} (${h.pity_used})`;
            })
            .join(", ");
          const extra = bucketHits.length > 6 ? ` +${bucketHits.length - 6}` : "";
          return [
            `<div style="font-weight:700;margin-bottom:4px;">${escapeHtml(bucket.label)} ${escapeHtml(t("stats.pullsUnit"))}</div>`,
            `<div>${escapeHtml(t("stats.pityHitCount", { count: bucket.count }))} (${pct}%)</div>`,
            preview
              ? `<div style="margin-top:4px;max-width:260px;white-space:normal;opacity:0.82;font-size:11px;">${preview}${extra}</div>`
              : "",
          ].join("");
        },
      },
      grid: { left: 32, right: 14, top: 26, bottom: 28 },
      xAxis: {
        type: "category",
        data: buckets.map((b) => b.label),
        axisLabel: {
          color: textColor,
          fontSize: fineMode ? 10 : 11,
          interval: fineMode && buckets.length > 12 ? 1 : 0,
        },
        axisLine: { lineStyle: { color: splitColor } },
      },
      yAxis: {
        type: "value",
        minInterval: 1,
        axisLabel: { color: textColor, fontSize: 11 },
        splitLine: { lineStyle: { color: splitColor, type: "dashed" } },
      },
      series: [
        {
          type: "bar",
          barMaxWidth: fineMode ? 18 : 30,
          label: {
            show: true,
            position: "top",
            color: textColor,
            fontSize: 10,
            fontWeight: 600,
            formatter: (item: unknown) => {
              if (!item || typeof item !== "object" || !("value" in item)) return "";
              const val = (item as { value?: unknown }).value;
              return typeof val === "number" && val > 0 ? String(val) : "";
            },
          },
          markLine:
            softBucketIdx >= 0 && softPityStart !== undefined
              ? {
                  symbol: "none",
                  silent: true,
                  lineStyle: { color: "#f43f5e", type: "dashed", width: 1.5 },
                  label: {
                    formatter: t("stats.pitySoftLine", { n: softPityStart }),
                    color: "#f43f5e",
                    fontSize: 10,
                    fontWeight: 600,
                  },
                  data: [{ xAxis: softBucketIdx }],
                }
              : undefined,
          data: buckets.map((b) => ({
            value: b.count,
            itemStyle: {
              borderRadius: [6, 6, 0, 0],
              color:
                b.min >= hotThreshold ? "#f43f5e" : b.max <= luckyThreshold ? "#10b981" : "#f59e0b",
            },
          })),
        },
      ],
    });

    const ro = new ResizeObserver(() => chart.resize());
    ro.observe(el);
    return () => {
      ro.disconnect();
      chart.dispose();
    };
  }, [
    buckets,
    hitsByBucket,
    totalHits,
    dark,
    hotThreshold,
    luckyThreshold,
    softPityStart,
    fineMode,
    itemNames,
    t,
  ]);

  return (
    <div className="space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2 text-[11px]">
          {summary && (
            <>
              <span className="rounded-md bg-emerald-500/12 px-2 py-0.5 font-semibold text-emerald-700 dark:text-emerald-300 tabular-nums">
                {t("stats.pityMin")} {summary.min}
              </span>
              <span className="rounded-md bg-amber-500/12 px-2 py-0.5 font-semibold text-amber-700 dark:text-amber-300 tabular-nums">
                {t("stats.pityMedian")} {summary.median.toFixed(1).replace(/\.0$/, "")}
              </span>
              <span className="rounded-md bg-rose-500/12 px-2 py-0.5 font-semibold text-rose-700 dark:text-rose-300 tabular-nums">
                {t("stats.pityMax")} {summary.max}
              </span>
            </>
          )}
        </div>

        <div className="inline-flex rounded-lg border border-border bg-muted/60 p-0.5 text-[11px]">
          <button
            type="button"
            onClick={() => setFineMode(false)}
            className={cn(
              "cursor-pointer rounded-md px-2 py-0.5 font-semibold transition-colors",
              !fineMode
                ? "bg-card text-foreground shadow-xs"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {t("stats.pityStep", { n: stdStep })}
          </button>
          <button
            type="button"
            onClick={() => setFineMode(true)}
            className={cn(
              "cursor-pointer rounded-md px-2 py-0.5 font-semibold transition-colors",
              fineMode
                ? "bg-card text-foreground shadow-xs"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            {t("stats.pityStep", { n: fineStep })}
          </button>
        </div>
      </div>

      <div ref={containerRef} className="h-56 w-full" />

      <div className="flex flex-wrap items-center gap-3 text-[11px] text-muted-foreground">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-xs bg-emerald-500" />
          {t("stats.pityEarly")} (1–{luckyThreshold})
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-xs bg-amber-500" />
          {t("stats.pityNormal")}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-2.5 w-2.5 rounded-xs bg-rose-500" />
          {t("stats.pityLate")} ({hotThreshold}+)
        </span>
      </div>
    </div>
  );
}
