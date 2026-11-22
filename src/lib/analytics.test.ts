import { describe, expect, it } from "vitest";
import type { BannerSegmentStats, FiveStarHit } from "@/api/bridge";
import {
  buildPityBuckets,
  computePitySummary,
  formatBackupStamp,
  maskUid,
  resolveSegmentTitle,
  slugifyProfileId,
} from "./analytics";

function makeHit(id: string, pity: number): FiveStarHit {
  return {
    record_id: id,
    item_id: "1010",
    raw_name: "Nanali",
    category: "character",
    obtained_at: "2026-05-01 12:00:00",
    pity_used: pity,
  };
}

describe("NTE analytics helpers", () => {
  it("builds pity buckets for both standard and fine step granularities", () => {
    const hits = [makeHit("a", 5), makeHit("b", 71), makeHit("c", 90)];
    const std = buildPityBuckets(hits, 90, 15);
    expect(std.buckets).toHaveLength(6);
    expect(std.buckets[0]).toMatchObject({ label: "1-15", count: 1 });
    expect(std.buckets[4]).toMatchObject({ label: "61-75", count: 1 });
    expect(std.buckets[5]).toMatchObject({ label: "76-90", count: 1 });

    const fine = buildPityBuckets(hits, 90, 5);
    expect(fine.buckets).toHaveLength(18);
    expect(fine.buckets[0]?.count).toBe(1);
    expect(fine.buckets[14]?.label).toBe("71-75");
    expect(fine.buckets[14]?.count).toBe(1);
  });

  it("computes min, median, max, and average pity summary", () => {
    expect(computePitySummary([])).toBeNull();
    const summary = computePitySummary([
      makeHit("1", 12),
      makeHit("2", 74),
      makeHit("3", 48),
      makeHit("4", 82),
    ]);
    expect(summary).toEqual({ min: 12, median: 61, max: 82, avg: 54 });
  });

  it("masks UIDs cleanly for privacy-safe share cards", () => {
    expect(maskUid("218216016349")).toBe("218***349");
    expect(maskUid("123456")).toBe("12***56");
    expect(maskUid("999")).toBe("****");
  });

  it("formats compact UTC backup stamps and deduplicates profile slugs", () => {
    expect(formatBackupStamp("20261122T113045.123Z")).toBe("2026-11-22 11:30:45 UTC");
    expect(slugifyProfileId("Main CN", "1001", ["default"])).toBe("main-cn");
    expect(slugifyProfileId("Main CN", "1001", ["main-cn"])).toBe("main-cn-2");
    expect(slugifyProfileId("国服大号", "218216016349", ["default"])).toBe("uid-218216016349");
  });

  it("resolves localized dual-banner and monthly segment titles", () => {
    const dualSeg: BannerSegmentStats = {
      segment_id: "phase:1.3:2026-08-13 06:00:00",
      version: "1.3",
      is_monthly_fallback: false,
      banners: [
        {
          occurrence_id: "Lottery_Canhong@2026-08",
          source_id: "Lottery_Canhong",
          run_number: 1,
          banner_key: "Lottery_Kachimingcheng_canhong",
          featured_item_id: "1036",
        },
        {
          occurrence_id: "Lottery_Nanali@2026-08",
          source_id: "Lottery_Nanali",
          run_number: 2,
          banner_key: "Lottery_Kachimingcheng_nanali",
          featured_item_id: "1010",
        },
      ],
      total_records: 10,
      total_pulls: 10,
      excluded_bonus_count: 0,
      s_count: 1,
      a_count: 1,
      b_count: 8,
      total_roll_points: 30,
      featured_s_count: 1,
      off_rate_s_count: 0,
      five_star_hits: [],
    };
    const title = resolveSegmentTitle(
      dualSeg,
      {
        Lottery_Kachimingcheng_canhong: "惑心谲影",
        Lottery_Kachimingcheng_nanali: "王牌一代目",
      },
      { "1036": "残虹", "1010": "娜娜莉" },
    );
    expect(title).toBe("惑心谲影 · 残虹 / 王牌一代目 · 娜娜莉");

    const monthlySeg: BannerSegmentStats = {
      ...dualSeg,
      segment_id: "month:2026-08",
      is_monthly_fallback: true,
      banners: [],
    };
    expect(resolveSegmentTitle(monthlySeg, {}, {})).toBe("2026-08");
  });
});
