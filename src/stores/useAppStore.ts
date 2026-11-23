import { create } from "zustand";
import {
  type AppInfo,
  type BackupEntry,
  type GachaRecord,
  type PoolGroup,
  type ProfileMeta,
  type ProfileOverview,
  type ProfileSummary,
  backendApi,
  isTauriRuntime,
} from "@/api/bridge";
import i18n, { type LocaleSetting, loadSavedLocaleSetting, resolveUiLocale } from "@/locales/i18n";
import type { UiLocaleCode } from "@/locales/resources";

export type NavTab = "dashboard" | "import" | "history" | "settings";
export type ThemeMode = "dark" | "light";

const ACTIVE_PROFILE_STORAGE_KEY = "nte-active-profile";
const DICT_URL_STORAGE_KEY = "nte-dict-pack-url";
const DICT_LAST_AUTO_CHECK_KEY = "nte-dict-last-auto-check";
const DICT_AUTO_CHECK_TTL_MS = 24 * 60 * 60 * 1000;
const DICT_UNKNOWN_COOLDOWN_MS = 5 * 60 * 1000;

interface AppStoreState {
  activeTab: NavTab;
  activePool: PoolGroup;
  theme: ThemeMode;
  localeSetting: LocaleSetting;
  locale: UiLocaleCode;
  itemNames: Record<string, string>;
  bannerNames: Record<string, string>;
  itemIcons: Record<string, string>;
  appInfo: AppInfo | null;
  profiles: ProfileMeta[];
  profileSummaries: ProfileSummary[];
  activeProfileId: string;
  overview: ProfileOverview | null;
  recordsByPool: Record<PoolGroup, GachaRecord[]>;
  backups: BackupEntry[];
  allBackups: BackupEntry[];
  loading: boolean;
  error: string | null;

  setActiveTab: (tab: NavTab) => void;
  setActivePool: (pool: PoolGroup) => void;
  setTheme: (theme: ThemeMode) => void;
  setLocaleSetting: (setting: LocaleSetting) => void;
  setActiveProfileId: (id: string) => Promise<void>;
  clearError: () => void;
  bootstrap: () => Promise<void>;
  refreshActiveProfile: () => Promise<void>;
  reloadDictionary: () => Promise<void>;
  autoSyncDictionary: (reason: "startup" | "unknown_items") => Promise<void>;
  createProfile: (meta: ProfileMeta) => Promise<ProfileMeta>;
  updateProfile: (meta: ProfileMeta) => Promise<ProfileMeta>;
  deleteProfile: (profileId: string) => Promise<void>;
  createManualBackup: (profileId?: string) => Promise<void>;
  restoreBackup: (filename: string) => Promise<ProfileMeta>;
  deleteBackup: (filename: string) => Promise<void>;
}

const emptyRecords: Record<PoolGroup, GachaRecord[]> = {
  limited_character: [],
  standard_character: [],
  arc_research: [],
  mystery_box: [],
};

const requestedIconIds = new Set<string>();
let dictAutoSyncInFlight = false;
let lastUnknownDictCheckAt = 0;
const initialSetting = loadSavedLocaleSetting();

function detectInitialTheme(): ThemeMode {
  if (typeof document !== "undefined") {
    return document.documentElement.classList.contains("dark") ? "dark" : "light";
  }
  return "dark";
}

function loadSavedProfileId(): string {
  if (typeof window !== "undefined") {
    return window.localStorage.getItem(ACTIVE_PROFILE_STORAGE_KEY) || "default";
  }
  return "default";
}

function saveActiveProfileId(id: string) {
  if (typeof window !== "undefined") {
    window.localStorage.setItem(ACTIVE_PROFILE_STORAGE_KEY, id);
  }
}

function hasUnknownMetadataRecords(recordsByPool: Record<PoolGroup, GachaRecord[]>): boolean {
  for (const list of Object.values(recordsByPool)) {
    for (const rec of list) {
      if (rec.rarity === "unknown" || rec.category === "unknown") {
        return true;
      }
    }
  }
  return false;
}

function collectPrioritizedItemIds(
  recordsByPool: Record<PoolGroup, GachaRecord[]>,
  overview: ProfileOverview | null,
): string[] {
  const seen = new Set<string>();
  const highPriority: string[] = [];
  const lowPriority: string[] = [];

  if (overview) {
    for (const pool of Object.values(overview.pools)) {
      for (const hit of pool.five_star_hits) {
        if (!hit.item_id || seen.has(hit.item_id)) continue;
        seen.add(hit.item_id);
        highPriority.push(hit.item_id);
      }
      for (const seg of pool.banner_segments) {
        for (const b of seg.banners) {
          if (!b.featured_item_id || seen.has(b.featured_item_id)) continue;
          seen.add(b.featured_item_id);
          highPriority.push(b.featured_item_id);
        }
      }
    }
  }

  for (const list of Object.values(recordsByPool)) {
    for (const rec of list) {
      if (!rec.item_id || seen.has(rec.item_id)) continue;
      seen.add(rec.item_id);
      if (rec.rarity === "S" || rec.rarity === "A") {
        highPriority.push(rec.item_id);
      } else {
        lowPriority.push(rec.item_id);
      }
    }
  }

  return [...highPriority, ...lowPriority];
}

export const useAppStore = create<AppStoreState>((set, get) => ({
  activeTab: "dashboard",
  activePool: "limited_character",
  theme: detectInitialTheme(),
  localeSetting: initialSetting,
  locale: resolveUiLocale(initialSetting),
  itemNames: {},
  bannerNames: {},
  itemIcons: {},
  appInfo: null,
  profiles: [],
  profileSummaries: [],
  activeProfileId: loadSavedProfileId(),
  overview: null,
  recordsByPool: emptyRecords,
  backups: [],
  allBackups: [],
  loading: false,
  error: null,

  setActiveTab: (activeTab) => set({ activeTab }),
  setActivePool: (activePool) => set({ activePool }),
  clearError: () => set({ error: null }),

  setTheme: (theme) => {
    if (typeof document !== "undefined") {
      document.documentElement.classList.toggle("dark", theme === "dark");
      window.localStorage.setItem("nte-theme", theme);
    }
    set({ theme });
  },

  setLocaleSetting: (localeSetting) => {
    const resolved = resolveUiLocale(localeSetting);
    void i18n.changeLanguage(resolved);
    if (typeof window !== "undefined") {
      window.localStorage.setItem("nte-locale", localeSetting);
    }
    set({ localeSetting, locale: resolved });
    void Promise.all([
      backendApi.getLocalizedItems(resolved),
      backendApi.getLocalizedBanners(resolved),
    ]).then(([itemNames, bannerNames]) => set({ itemNames, bannerNames }));
  },

  setActiveProfileId: async (id) => {
    saveActiveProfileId(id);
    set({ activeProfileId: id, error: null });
    await get().refreshActiveProfile();
  },

  bootstrap: async () => {
    set({ loading: true, error: null });
    try {
      const currentLocale = get().locale;
      const [appInfo, profileSummaries, itemNames, bannerNames, allBackups] = await Promise.all([
        backendApi.getAppInfo(),
        backendApi.listProfileSummaries(),
        backendApi.getLocalizedItems(currentLocale),
        backendApi.getLocalizedBanners(currentLocale),
        backendApi.listAllBackups(),
      ]);
      const profiles = profileSummaries.map((s) => s.profile);
      const savedId = get().activeProfileId;
      const activeProfileId = profiles.some((p) => p.profile_id === savedId)
        ? savedId
        : (profiles[0]?.profile_id ?? "default");
      saveActiveProfileId(activeProfileId);
      set({
        appInfo,
        profiles,
        profileSummaries,
        activeProfileId,
        itemNames,
        bannerNames,
        allBackups,
      });
      await get().refreshActiveProfile();
      // Silently check for hot-updated dictionary packs in the background (24h TTL, offline-safe)
      void get().autoSyncDictionary("startup");
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    } finally {
      set({ loading: false });
    }
  },

  refreshActiveProfile: async () => {
    const profileId = get().activeProfileId;
    try {
      const [overview, lim, std, arc, box, backups, allBackups, profileSummaries] =
        await Promise.all([
          backendApi.getProfileOverview(profileId),
          backendApi.getPoolRecords(profileId, "limited_character"),
          backendApi.getPoolRecords(profileId, "standard_character"),
          backendApi.getPoolRecords(profileId, "arc_research"),
          backendApi.getPoolRecords(profileId, "mystery_box"),
          backendApi.listBackups(profileId),
          backendApi.listAllBackups(),
          backendApi.listProfileSummaries(),
        ]);
      const recordsByPool: Record<PoolGroup, GachaRecord[]> = {
        limited_character: lim,
        standard_character: std,
        arc_research: arc,
        mystery_box: box,
      };
      set({
        overview,
        backups,
        allBackups,
        profileSummaries,
        profiles: profileSummaries.map((s) => s.profile),
        recordsByPool,
      });

      if (hasUnknownMetadataRecords(recordsByPool)) {
        void get().autoSyncDictionary("unknown_items");
      }

      // Lazily fetch & cache official NTE character/Arc avatars for all visible items
      const allIds = collectPrioritizedItemIds(recordsByPool, overview);
      const missing = allIds.filter((id) => !requestedIconIds.has(id));
      if (missing.length > 0) {
        for (const id of missing) requestedIconIds.add(id);
        void backendApi
          .getItemIcons(missing)
          .then((loaded) => {
            if (Object.keys(loaded).length > 0) {
              set((state) => ({ itemIcons: { ...state.itemIcons, ...loaded } }));
            }
          })
          .catch(() => {
            for (const id of missing) requestedIconIds.delete(id);
          });
      }
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  reloadDictionary: async () => {
    const currentLocale = get().locale;
    try {
      const [appInfo, itemNames, bannerNames] = await Promise.all([
        backendApi.getAppInfo(),
        backendApi.getLocalizedItems(currentLocale),
        backendApi.getLocalizedBanners(currentLocale),
      ]);
      requestedIconIds.clear();
      set({ appInfo, itemNames, bannerNames });
      await get().refreshActiveProfile();
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  autoSyncDictionary: async (reason) => {
    if (!isTauriRuntime() || dictAutoSyncInFlight) return;
    const now = Date.now();
    if (reason === "startup" && typeof window !== "undefined") {
      const last = Number(window.localStorage.getItem(DICT_LAST_AUTO_CHECK_KEY) || "0");
      if (Number.isFinite(last) && last > 0 && now - last < DICT_AUTO_CHECK_TTL_MS) {
        return;
      }
    }
    if (reason === "unknown_items" && now - lastUnknownDictCheckAt < DICT_UNKNOWN_COOLDOWN_MS) {
      return;
    }

    dictAutoSyncInFlight = true;
    if (reason === "unknown_items") {
      lastUnknownDictCheckAt = now;
    }
    try {
      const customUrl =
        typeof window !== "undefined"
          ? window.localStorage.getItem(DICT_URL_STORAGE_KEY)?.trim() || undefined
          : undefined;
      const targetUrl = customUrl || get().appInfo?.default_dict_url;
      const res = await backendApi.updateDictPackOnline(targetUrl, false);
      if (typeof window !== "undefined") {
        window.localStorage.setItem(DICT_LAST_AUTO_CHECK_KEY, String(now));
      }
      if (!res.already_up_to_date) {
        await get().reloadDictionary();
      }
    } catch {
      // Offline-first: ignore silent background sync errors gracefully
    } finally {
      dictAutoSyncInFlight = false;
    }
  },

  createProfile: async (meta) => {
    const created = await backendApi.createProfile(meta);
    saveActiveProfileId(created.profile_id);
    set({ activeProfileId: created.profile_id, error: null });
    await get().refreshActiveProfile();
    return created;
  },

  updateProfile: async (meta) => {
    const updated = await backendApi.updateProfile(meta);
    set({ error: null });
    await get().refreshActiveProfile();
    return updated;
  },

  deleteProfile: async (profileId) => {
    const remaining = await backendApi.deleteProfile(profileId);
    const profiles = remaining.map((s) => s.profile);
    const currentId = get().activeProfileId;
    const nextId = profiles.some((p) => p.profile_id === currentId)
      ? currentId
      : (profiles[0]?.profile_id ?? "default");
    saveActiveProfileId(nextId);
    set({
      profileSummaries: remaining,
      profiles,
      activeProfileId: nextId,
      error: null,
    });
    await get().refreshActiveProfile();
  },

  createManualBackup: async (profileId) => {
    const target = profileId ?? get().activeProfileId;
    const allBackups = await backendApi.createManualBackup(target);
    const backups = allBackups.filter((b) => b.profile_id === get().activeProfileId);
    set({ allBackups, backups, error: null });
  },

  restoreBackup: async (filename) => {
    const restoredProfile = await backendApi.restoreBackup(filename);
    saveActiveProfileId(restoredProfile.profile_id);
    set({ activeProfileId: restoredProfile.profile_id, error: null });
    await get().refreshActiveProfile();
    return restoredProfile;
  },

  deleteBackup: async (filename) => {
    const allBackups = await backendApi.deleteBackup(filename);
    const backups = allBackups.filter((b) => b.profile_id === get().activeProfileId);
    set({ allBackups, backups, error: null });
  },
}));
