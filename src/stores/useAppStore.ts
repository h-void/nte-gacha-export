import { create } from "zustand";
import {
  type AppInfo,
  type BackupEntry,
  type GachaRecord,
  type PoolGroup,
  type ProfileMeta,
  type ProfileOverview,
  backendApi,
} from "@/api/bridge";
import i18n, { type LocaleSetting, loadSavedLocaleSetting, resolveUiLocale } from "@/locales/i18n";
import type { UiLocaleCode } from "@/locales/resources";

export type NavTab = "dashboard" | "import" | "history" | "settings";
export type ThemeMode = "dark" | "light";

interface AppStoreState {
  activeTab: NavTab;
  activePool: PoolGroup;
  theme: ThemeMode;
  localeSetting: LocaleSetting;
  locale: UiLocaleCode;
  itemNames: Record<string, string>;
  itemIcons: Record<string, string>;
  appInfo: AppInfo | null;
  profiles: ProfileMeta[];
  activeProfileId: string;
  overview: ProfileOverview | null;
  recordsByPool: Record<PoolGroup, GachaRecord[]>;
  backups: BackupEntry[];
  loading: boolean;
  error: string | null;

  setActiveTab: (tab: NavTab) => void;
  setActivePool: (pool: PoolGroup) => void;
  setTheme: (theme: ThemeMode) => void;
  setLocaleSetting: (setting: LocaleSetting) => void;
  setActiveProfileId: (id: string) => Promise<void>;
  bootstrap: () => Promise<void>;
  refreshActiveProfile: () => Promise<void>;
  reloadDictionary: () => Promise<void>;
}

const emptyRecords: Record<PoolGroup, GachaRecord[]> = {
  limited_character: [],
  standard_character: [],
  arc_research: [],
  mystery_box: [],
};

const requestedIconIds = new Set<string>();
const initialSetting = loadSavedLocaleSetting();

function detectInitialTheme(): ThemeMode {
  if (typeof document !== "undefined") {
    return document.documentElement.classList.contains("dark") ? "dark" : "light";
  }
  return "dark";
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
  itemIcons: {},
  appInfo: null,
  profiles: [],
  activeProfileId: "default",
  overview: null,
  recordsByPool: emptyRecords,
  backups: [],
  loading: false,
  error: null,

  setActiveTab: (activeTab) => set({ activeTab }),
  setActivePool: (activePool) => set({ activePool }),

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
    void backendApi.getLocalizedItems(resolved).then((itemNames) => set({ itemNames }));
  },

  setActiveProfileId: async (id) => {
    set({ activeProfileId: id });
    await get().refreshActiveProfile();
  },

  bootstrap: async () => {
    set({ loading: true, error: null });
    try {
      const currentLocale = get().locale;
      const [appInfo, profiles, itemNames] = await Promise.all([
        backendApi.getAppInfo(),
        backendApi.listProfiles(),
        backendApi.getLocalizedItems(currentLocale),
      ]);
      const activeProfileId = profiles[0]?.profile_id ?? "default";
      set({ appInfo, profiles, activeProfileId, itemNames });
      await get().refreshActiveProfile();
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    } finally {
      set({ loading: false });
    }
  },

  refreshActiveProfile: async () => {
    const profileId = get().activeProfileId;
    try {
      const [overview, lim, std, arc, box, backups] = await Promise.all([
        backendApi.getProfileOverview(profileId),
        backendApi.getPoolRecords(profileId, "limited_character"),
        backendApi.getPoolRecords(profileId, "standard_character"),
        backendApi.getPoolRecords(profileId, "arc_research"),
        backendApi.getPoolRecords(profileId, "mystery_box"),
        backendApi.listBackups(profileId),
      ]);
      const recordsByPool: Record<PoolGroup, GachaRecord[]> = {
        limited_character: lim,
        standard_character: std,
        arc_research: arc,
        mystery_box: box,
      };
      set({ overview, backups, recordsByPool });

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
      const [appInfo, itemNames] = await Promise.all([
        backendApi.getAppInfo(),
        backendApi.getLocalizedItems(currentLocale),
      ]);
      requestedIconIds.clear();
      set({ appInfo, itemNames });
      await get().refreshActiveProfile();
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },
}));
