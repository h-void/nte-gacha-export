import { BarChart } from "echarts/charts";
import { GridComponent, TooltipComponent } from "echarts/components";
import * as echarts from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import { useEffect, useMemo, useRef } from "react";
import type { FiveStarHit } from "@/api/bridge";

echarts.use([BarChart, GridComponent, TooltipComponent, CanvasRenderer]);

interface PityDistributionChartProps {
  hits: FiveStarHit[];
  hardPity: number;
  softPityStart?: number;
  dark: boolean;
}

interface Bucket {
  label: string;
  min: number;
  max: number;
  count: number;
}

function buildBuckets(hits: FiveStarHit[], hardPity: number): Bucket[] {
  const step = hardPity <= 20 ? 5 : hardPity <= 60 ? 10 : 15;
  const buckets: Bucket[] = [];
  for (let start = 1; start <= hardPity; start += step) {
    const end = Math.min(hardPity, start + step - 1);
    buckets.push({
      label: `${start}-${end}`,
      min: start,
      max: end,
      count: 0,
    });
  }
  for (const hit of hits) {
    const clamped = Math.max(1, Math.min(hardPity, hit.pity_used));
    const idx = Math.min(buckets.length - 1, Math.floor((clamped - 1) / step));
    const target = buckets[idx];
    if (target) target.count += 1;
  }
  return buckets;
}

export function PityDistributionChart({
  hits,
  hardPity,
  softPityStart,
  dark,
}: PityDistributionChartProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const buckets = useMemo(() => buildBuckets(hits, hardPity), [hits, hardPity]);
  const hotThreshold = softPityStart ?? Math.round(hardPity * 0.75);
  const luckyThreshold = Math.max(10, Math.round(hardPity * 0.35));

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return undefined;
    const chart = echarts.init(el);
    const textColor = dark ? "#9aa5bc" : "#5a6070";
    const splitColor = dark ? "#283247" : "#e2dfd6";

    chart.setOption({
      tooltip: { trigger: "axis", axisPointer: { type: "shadow" } },
      grid: { left: 34, right: 14, top: 18, bottom: 26 },
      xAxis: {
        type: "category",
        data: buckets.map((b) => b.label),
        axisLabel: { color: textColor, fontSize: 11 },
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
          barMaxWidth: 30,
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
  }, [buckets, dark, hotThreshold, luckyThreshold]);

  return <div ref={containerRef} className="h-56 w-full" />;
}
