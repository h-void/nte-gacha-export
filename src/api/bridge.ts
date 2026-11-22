export type PoolGroup = "limited_character" | "standard_character" | "arc_research" | "mystery_box";

export type ItemCategory =
  | "character"
  | "arc"
  | "outfit"
  | "glider"
  | "vehicle"
  | "vehicle_module"
  | "item"
  | "unknown";

export type Rarity = "S" | "A" | "B" | "unknown";

export type RollType =
  | "dice"
  | "points_gift"
  | "slumberland"
  | "chase_reward"
  | "arc_pull"
  | "mystery_single";

export interface RecordSource {
  method: "offline_pcap" | "import_native_json" | "import_community_json" | "import_csv" | "manual";
  locale?: string;
}

export interface GachaRecord {
  record_id: string;
  pool_group: PoolGroup;
  banner_id?: string;
  occurrence_id?: string;
  obtained_at: string;
  event_ordinal: number;
  item_id: string;
  raw_name: string;
  category: ItemCategory;
  rarity: Rarity;
  quantity: number;
  roll_type: RollType;
  roll_points?: number;
  counts_as_pull: boolean;
  source: RecordSource;
}

export interface ProfileMeta {
  profile_id: string;
  uid?: string;
  label: string;
  region?: string;
  timezone_offset: string;
}

export interface ProfileSummary {
  profile: ProfileMeta;
  total_pulls: number;
  s_count: number;
  updated_at: string;
}

export interface GachaRule {
  rule_id: string;
  pool_group: PoolGroup;
  hard_pity_s: number;
  soft_pity_start_s?: number;
  hard_up_pity_s?: number;
  pickup_win_rate_s?: number;
  has_guarantee_s: boolean;
}

export interface FiveStarHit {
  record_id: string;
  item_id: string;
  raw_name: string;
  category: ItemCategory;
  obtained_at: string;
  banner_id?: string;
  pity_used: number;
  is_rate_up?: boolean;
}

export interface PityBucket {
  label: string;
  min: number;
  max: number;
  count: number;
}

export interface BannerSegmentBannerRef {
  occurrence_id: string;
  source_id: string;
  run_number: number;
  banner_key?: string;
  featured_item_id?: string;
}

export interface BannerSegmentStats {
  segment_id: string;
  version?: string;
  active_from?: string;
  active_until?: string;
  is_monthly_fallback: boolean;
  banners: BannerSegmentBannerRef[];
  total_records: number;
  total_pulls: number;
  excluded_bonus_count: number;
  s_count: number;
  a_count: number;
  b_count: number;
  total_roll_points: number;
  average_pulls_per_s?: number;
  featured_s_count: number;
  off_rate_s_count: number;
  five_star_hits: FiveStarHit[];
  earliest_time?: string;
  latest_time?: string;
}

export interface PoolStats {
  pool_group: PoolGroup;
  rule: GachaRule;
  total_records: number;
  total_pulls: number;
  excluded_bonus_count: number;
  current_pity_s: number;
  s_count: number;
  a_count: number;
  b_count: number;
  average_pulls_per_s?: number;
  total_roll_points: number;
  five_star_hits: FiveStarHit[];
  pity_distribution: PityBucket[];
  banner_segments: BannerSegmentStats[];
  monthly_segments: BannerSegmentStats[];
  featured_s_count: number;
  off_rate_s_count: number;
  featured_win_rate?: number;
  next_s_guaranteed_up?: boolean;
  earliest_time?: string;
  latest_time?: string;
}

export interface ProfileOverview {
  total_pulls: number;
  total_s_count: number;
  pools: Record<PoolGroup, PoolStats>;
}

export interface DictManifest {
  pack_version: string;
  generated_at: string;
  game_version: string;
  source: string;
  locales: string[];
  item_count: number;
}

export type DictOrigin = "bundled" | "local_hot_update";

export interface AppInfo {
  version: string;
  dict_origin: DictOrigin;
  dict_manifest: DictManifest;
  supported_locales: string[];
  default_dict_url: string;
}

export interface DictUpdateSummary {
  pack_version: string;
  game_version: string;
  item_count: number;
  locales_count: number;
  origin: DictOrigin;
  backfilled_records: number;
  already_up_to_date: boolean;
}

export type BackupKind = "auto" | "manual" | "deleted";

export interface BackupEntry {
  filename: string;
  profile_id: string;
  kind: BackupKind;
  label?: string;
  uid?: string;
  created_at: string;
  size_bytes: number;
  total_pulls: number;
  s_count: number;
}

export interface ImportSummary {
  detected_format: string;
  total_added: number;
  total_duplicates: number;
}

export interface PcapImportSummary {
  capture_format: string;
  total_packets: number;
  udp_datagrams: number;
  total_added: number;
  total_duplicates: number;
  warnings: string[];
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

function emptyPoolStats(pool: PoolGroup): PoolStats {
  const rules: Record<PoolGroup, GachaRule> = {
    limited_character: {
      rule_id: "monopoly_limited",
      pool_group: "limited_character",
      hard_pity_s: 90,
      soft_pity_start_s: 70,
      hard_up_pity_s: 90,
      pickup_win_rate_s: 100,
      has_guarantee_s: false,
    },
    standard_character: {
      rule_id: "monopoly_standard",
      pool_group: "standard_character",
      hard_pity_s: 90,
      soft_pity_start_s: 70,
      has_guarantee_s: false,
    },
    arc_research: {
      rule_id: "fork_lottery_s",
      pool_group: "arc_research",
      hard_pity_s: 60,
      hard_up_pity_s: 80,
      pickup_win_rate_s: 25,
      has_guarantee_s: true,
    },
    mystery_box: {
      rule_id: "mystery_box",
      pool_group: "mystery_box",
      hard_pity_s: 15,
      hard_up_pity_s: 15,
      has_guarantee_s: false,
    },
  };
  return {
    pool_group: pool,
    rule: rules[pool],
    total_records: 0,
    total_pulls: 0,
    excluded_bonus_count: 0,
    current_pity_s: 0,
    s_count: 0,
    a_count: 0,
    b_count: 0,
    total_roll_points: 0,
    five_star_hits: [],
    pity_distribution: [],
    banner_segments: [],
    monthly_segments: [],
    featured_s_count: 0,
    off_rate_s_count: 0,
  };
}

export const backendApi = {
  async getAppInfo(): Promise<AppInfo> {
    if (isTauriRuntime()) {
      return tauriInvoke<AppInfo>("get_app_info");
    }
    return {
      version: "0.1.0-preview",
      dict_origin: "bundled",
      default_dict_url: "https://raw.githubusercontent.com/h-void/nte-gacha-export/main/dict-pack",
      supported_locales: ["zh-Hans", "zh-Hant", "en", "ja", "ko", "de", "es", "fr", "ru"],
      dict_manifest: {
        pack_version: "2026.11.21",
        generated_at: new Date().toISOString(),
        game_version: "1.5",
        source: "Waifus-Grace/NTE_Assets",
        locales: ["de", "en", "es", "fr", "ja", "ko", "ru", "zh-Hans", "zh-Hant"],
        item_count: 185,
      },
    };
  },

  async getLocalizedItems(locale: string): Promise<Record<string, string>> {
    if (isTauriRuntime()) {
      return tauriInvoke<Record<string, string>>("get_localized_items", { locale });
    }
    return {};
  },

  async getLocalizedBanners(locale: string): Promise<Record<string, string>> {
    if (isTauriRuntime()) {
      return tauriInvoke<Record<string, string>>("get_localized_banners", { locale });
    }
    return {};
  },

  async updateDictPackOnline(baseUrl?: string, force = false): Promise<DictUpdateSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<DictUpdateSummary>("update_dict_pack_online", {
        baseUrl: baseUrl || null,
        force,
      });
    }
    return {
      pack_version: "2026.11.21",
      game_version: "1.5",
      item_count: 185,
      locales_count: 9,
      origin: "bundled",
      backfilled_records: 0,
      already_up_to_date: true,
    };
  },

  async importDictPackDir(sourceDir: string): Promise<DictUpdateSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<DictUpdateSummary>("import_dict_pack_dir", { sourceDir });
    }
    return {
      pack_version: "2026.11.21",
      game_version: "1.5",
      item_count: 185,
      locales_count: 9,
      origin: "local_hot_update",
      backfilled_records: 0,
      already_up_to_date: false,
    };
  },

  async listProfiles(): Promise<ProfileMeta[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileMeta[]>("list_profiles");
    }
    return [
      {
        profile_id: "default",
        uid: "218216016349",
        label: "Default",
        region: "CN",
        timezone_offset: "+08:00",
      },
    ];
  },

  async listProfileSummaries(): Promise<ProfileSummary[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileSummary[]>("list_profile_summaries");
    }
    const profiles = await this.listProfiles();
    return profiles.map((profile) => ({
      profile,
      total_pulls: 0,
      s_count: 0,
      updated_at: new Date().toISOString(),
    }));
  },

  async createProfile(meta: ProfileMeta): Promise<ProfileMeta> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileMeta>("create_profile", { meta });
    }
    return meta;
  },

  async updateProfile(meta: ProfileMeta): Promise<ProfileMeta> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileMeta>("update_profile", { meta });
    }
    return meta;
  },

  async deleteProfile(profileId: string): Promise<ProfileSummary[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileSummary[]>("delete_profile", { profileId });
    }
    return this.listProfileSummaries();
  },

  async getProfileOverview(profileId: string): Promise<ProfileOverview> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileOverview>("get_profile_overview", {
        profileId,
      });
    }
    return {
      total_pulls: 0,
      total_s_count: 0,
      pools: {
        limited_character: emptyPoolStats("limited_character"),
        standard_character: emptyPoolStats("standard_character"),
        arc_research: emptyPoolStats("arc_research"),
        mystery_box: emptyPoolStats("mystery_box"),
      },
    };
  },

  async getPoolRecords(profileId: string, poolGroup: PoolGroup): Promise<GachaRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<GachaRecord[]>("get_pool_records", {
        profileId,
        poolGroup,
      });
    }
    return [];
  },

  async importPcapFile(profileId: string, filePath: string): Promise<PcapImportSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<PcapImportSummary>("import_pcap_file", {
        profileId,
        filePath,
      });
    }
    return {
      capture_format: "pcapng",
      total_packets: 0,
      udp_datagrams: 0,
      total_added: 0,
      total_duplicates: 0,
      warnings: ["BROWSER_PREVIEW_ONLY"],
    };
  },

  async importPcapBytes(profileId: string, bytes: Uint8Array): Promise<PcapImportSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<PcapImportSummary>("import_pcap_bytes", {
        profileId,
        bytes: Array.from(bytes),
      });
    }
    return {
      capture_format: "pcapng",
      total_packets: 0,
      udp_datagrams: 0,
      total_added: 0,
      total_duplicates: 0,
      warnings: ["BROWSER_PREVIEW_ONLY"],
    };
  },

  async importJsonContent(profileId: string, rawJson: string): Promise<ImportSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<ImportSummary>("import_json_content", {
        profileId,
        rawJson,
      });
    }
    return {
      detected_format: "browser-preview",
      total_added: 0,
      total_duplicates: 0,
    };
  },

  async exportProfileFile(
    profileId: string,
    format: "json" | "csv" | "xlsx",
    locale: string,
    outPath: string,
  ): Promise<void> {
    if (isTauriRuntime()) {
      return tauriInvoke<void>("export_profile_file", {
        profileId,
        format,
        locale,
        outPath,
      });
    }
  },

  async listBackups(profileId: string): Promise<BackupEntry[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<BackupEntry[]>("list_backups", { profileId });
    }
    return [];
  },

  async listAllBackups(): Promise<BackupEntry[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<BackupEntry[]>("list_all_backups");
    }
    return [];
  },

  async createManualBackup(profileId: string): Promise<BackupEntry[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<BackupEntry[]>("create_manual_backup", { profileId });
    }
    return [];
  },

  async restoreBackup(filename: string): Promise<ProfileMeta> {
    if (isTauriRuntime()) {
      return tauriInvoke<ProfileMeta>("restore_backup", { filename });
    }
    return {
      profile_id: "default",
      label: "Default",
      timezone_offset: "+08:00",
    };
  },

  async deleteBackup(filename: string): Promise<BackupEntry[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<BackupEntry[]>("delete_backup", { filename });
    }
    return [];
  },

  async saveShareImage(pngBase64: string, outPath: string): Promise<void> {
    if (isTauriRuntime()) {
      return tauriInvoke<void>("save_share_image", { pngBase64, outPath });
    }
  },

  async getItemIcons(itemIds: string[]): Promise<Record<string, string>> {
    if (isTauriRuntime() && itemIds.length > 0) {
      return tauriInvoke<Record<string, string>>("get_item_icons", { itemIds });
    }
    return {};
  },
};
