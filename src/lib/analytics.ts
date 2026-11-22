import type {
  BannerSegmentBannerRef,
  BannerSegmentStats,
  FiveStarHit,
  PityBucket,
} from "@/api/bridge";

export interface PitySummary {
  min: number;
  median: number;
  max: number;
  avg: number;
}

export function defaultStepForHardPity(hardPity: number): number {
  if (hardPity <= 20) return 5;
  if (hardPity <= 60) return 10;
  return 15;
}

export function fineStepForHardPity(hardPity: number): number {
  return hardPity <= 20 ? 3 : 5;
}

export function buildPityBuckets(
  hits: FiveStarHit[],
  hardPity: number,
  step = defaultStepForHardPity(hardPity),
): { buckets: PityBucket[]; hitsByBucket: FiveStarHit[][] } {
  const cap = Math.max(1, hardPity);
  const safeStep = Math.max(1, step);
  const buckets: PityBucket[] = [];
  const hitsByBucket: FiveStarHit[][] = [];

  for (let start = 1; start <= cap; start += safeStep) {
    const end = Math.min(cap, start + safeStep - 1);
    buckets.push({
      label: start === end ? `${start}` : `${start}-${end}`,
      min: start,
      max: end,
      count: 0,
    });
    hitsByBucket.push([]);
  }

  for (const hit of hits) {
    const clamped = Math.max(1, Math.min(cap, hit.pity_used));
    const idx = Math.min(buckets.length - 1, Math.floor((clamped - 1) / safeStep));
    const bucket = buckets[idx];
    const list = hitsByBucket[idx];
    if (bucket && list) {
      bucket.count += 1;
      list.push(hit);
    }
  }

  return { buckets, hitsByBucket };
}

export function computePitySummary(hits: FiveStarHit[]): PitySummary | null {
  if (hits.length === 0) return null;
  const sorted = hits.map((h) => h.pity_used).toSorted((a, b) => a - b);
  const min = sorted[0] ?? 0;
  const max = sorted[sorted.length - 1] ?? 0;
  const mid = Math.floor(sorted.length / 2);
  const median =
    sorted.length % 2 === 1
      ? (sorted[mid] ?? 0)
      : ((sorted[mid - 1] ?? 0) + (sorted[mid] ?? 0)) / 2;
  const sum = sorted.reduce((acc, n) => acc + n, 0);
  return {
    min,
    median,
    max,
    avg: sum / sorted.length,
  };
}

export function maskUid(uid: string): string {
  const trimmed = uid.trim();
  if (trimmed.length <= 4) return "****";
  if (trimmed.length <= 7) {
    return `${trimmed.slice(0, 2)}***${trimmed.slice(-2)}`;
  }
  return `${trimmed.slice(0, 3)}***${trimmed.slice(-3)}`;
}

export function formatBackupStamp(raw: string): string {
  // Expected format: YYYYMMDDTHHMMSS.mmmZ or YYYYMMDDTHHMMSSZ
  const match = /^(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2})/.exec(raw);
  if (!match) return raw;
  const [, y, m, d, hh, mm, ss] = match;
  return `${y}-${m}-${d} ${hh}:${mm}:${ss} UTC`;
}

export function slugifyProfileId(
  label: string,
  uid: string | undefined,
  existingIds: string[],
): string {
  const existing = new Set(existingIds.map((id) => id.toLowerCase()));
  const cleanedUid = (uid ?? "").replace(/[^a-zA-Z0-9_-]/g, "").slice(0, 24);
  const cleanedLabel = label
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 24);

  let base = cleanedLabel || (cleanedUid ? `uid-${cleanedUid}` : "profile");
  if (base.length > 48) base = base.slice(0, 48);

  if (!existing.has(base.toLowerCase())) {
    return base;
  }
  for (let i = 2; i < 1000; i += 1) {
    const candidate = `${base}-${i}`;
    if (!existing.has(candidate.toLowerCase())) {
      return candidate;
    }
  }
  return `${base}-${Date.now().toString(36)}`;
}

export function resolveBannerRefDisplay(
  ref: BannerSegmentBannerRef,
  bannerNames: Record<string, string>,
  itemNames: Record<string, string>,
): { title: string; featuredName?: string } {
  const featuredName = ref.featured_item_id ? itemNames[ref.featured_item_id] : undefined;
  const bannerTitle = ref.banner_key ? bannerNames[ref.banner_key] : undefined;

  if (bannerTitle && featuredName && !bannerTitle.includes(featuredName)) {
    return { title: `${bannerTitle} · ${featuredName}`, featuredName };
  }
  if (bannerTitle) {
    return { title: bannerTitle, featuredName };
  }
  if (featuredName) {
    return { title: featuredName, featuredName };
  }
  return { title: ref.source_id.replace(/^(Fork)?Lottery_/, ""), featuredName };
}

export function resolveSegmentTitle(
  segment: BannerSegmentStats,
  bannerNames: Record<string, string>,
  itemNames: Record<string, string>,
): string {
  if (segment.is_monthly_fallback) {
    return segment.segment_id.replace(/^month:/, "");
  }
  if (segment.banners.length === 0) {
    return segment.segment_id;
  }
  return segment.banners
    .map((b) => resolveBannerRefDisplay(b, bannerNames, itemNames).title)
    .join(" / ");
}
