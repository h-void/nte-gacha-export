import {
  BarChart3,
  Check,
  ChevronDown,
  Download,
  HardDrive,
  History,
  Languages,
  Moon,
  Settings,
  Sun,
  UserRound,
  Users,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { BrandMark } from "@/components/BrandMark";
import { Badge } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";
import { UI_LOCALES } from "@/locales/resources";
import { DashboardPage } from "@/pages/DashboardPage";
import { HistoryPage } from "@/pages/HistoryPage";
import { ImportPage } from "@/pages/ImportPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { type NavTab, useAppStore } from "@/stores/useAppStore";

const NAV_ITEMS: { id: NavTab; icon: typeof BarChart3 }[] = [
  { id: "dashboard", icon: BarChart3 },
  { id: "import", icon: Download },
  { id: "history", icon: History },
  { id: "settings", icon: Settings },
];

export function App() {
  const { t } = useTranslation();
  const {
    activeTab,
    setActiveTab,
    bootstrap,
    error,
    theme,
    setTheme,
    locale,
    localeSetting,
    setLocaleSetting,
    profileSummaries,
    activeProfileId,
    setActiveProfileId,
    overview,
  } = useAppStore();

  const [localeMenuOpen, setLocaleMenuOpen] = useState(false);
  const [profileMenuOpen, setProfileMenuOpen] = useState(false);
  const localeMenuRef = useRef<HTMLDivElement | null>(null);
  const profileMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = `${t("app.title")} — ${t("app.subtitle")}`;
  }, [locale, t]);

  useEffect(() => {
    const onDocClick = (ev: MouseEvent) => {
      if (!(ev.target instanceof Node)) return;
      if (localeMenuRef.current && !localeMenuRef.current.contains(ev.target)) {
        setLocaleMenuOpen(false);
      }
      if (profileMenuRef.current && !profileMenuRef.current.contains(ev.target)) {
        setProfileMenuOpen(false);
      }
    };
    document.addEventListener("click", onDocClick);
    return () => document.removeEventListener("click", onDocClick);
  }, []);

  const activeSummary =
    profileSummaries.find((s) => s.profile.profile_id === activeProfileId) ?? profileSummaries[0];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <aside className="flex w-60 shrink-0 flex-col border-r border-border bg-card p-4">
        <div className="mb-6 flex items-center gap-2.5">
          <BrandMark size="sm" />
          <div className="min-w-0 leading-tight">
            <h1 className="truncate text-[14px] font-bold tracking-tight text-foreground">
              {t("app.title")}
            </h1>
            <p className="truncate text-[11px] text-muted-foreground">{t("app.subtitle")}</p>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1">
          {NAV_ITEMS.map(({ id, icon: Icon }) => (
            <button
              key={id}
              type="button"
              onClick={() => setActiveTab(id)}
              className={cn(
                "flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-sm font-medium transition-colors",
                activeTab === id
                  ? "bg-amber-500/15 font-semibold text-amber-700 dark:text-amber-300"
                  : "text-muted-foreground hover:bg-accent hover:text-foreground",
              )}
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span>{t(`nav.${id}`)}</span>
            </button>
          ))}
        </nav>

        <div className="mt-4 border-t border-border pt-3">
          <Badge
            variant="default"
            className="w-full justify-center border border-border py-1 text-[11px]"
          >
            <HardDrive className="h-3.5 w-3.5 shrink-0" />
            <span className="truncate">{t("app.safeBadge")}</span>
          </Badge>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <header className="sticky top-0 z-30 flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border bg-card/90 px-6 backdrop-blur">
          <div className="flex items-center gap-2.5">
            <h2 className="text-sm font-bold text-foreground">{t(`nav.${activeTab}`)}</h2>
            {overview && overview.total_pulls > 0 && (
              <span className="rounded-full bg-muted px-2.5 py-0.5 text-[11px] font-semibold text-muted-foreground tabular-nums">
                {overview.total_pulls} · S {overview.total_s_count}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            {/* Rich Multi-Account Switcher Popover */}
            <div ref={profileMenuRef} className="relative">
              <button
                type="button"
                onClick={() => setProfileMenuOpen((v) => !v)}
                className="inline-flex h-8 max-w-[240px] cursor-pointer items-center gap-2 rounded-lg border border-border bg-background px-2.5 text-xs font-semibold text-foreground transition-colors hover:border-amber-500/60"
              >
                <UserRound className="h-3.5 w-3.5 shrink-0 text-amber-500" />
                <span className="truncate">
                  {activeSummary
                    ? activeSummary.profile.label ||
                      (activeSummary.profile.uid
                        ? `UID ${activeSummary.profile.uid}`
                        : activeSummary.profile.profile_id)
                    : activeProfileId}
                </span>
                {activeSummary?.profile.region && (
                  <span className="shrink-0 rounded bg-muted px-1 py-0.2 text-[10px] text-muted-foreground">
                    {activeSummary.profile.region}
                  </span>
                )}
                <ChevronDown className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
              </button>

              {profileMenuOpen && (
                <div className="absolute right-0 top-[calc(100%+6px)] z-50 w-72 rounded-xl border border-border bg-card p-2 shadow-xl">
                  <div className="mb-1.5 flex items-center justify-between px-2 py-1 text-[11px] font-semibold text-muted-foreground">
                    <span>{t("profiles.switcherTitle")}</span>
                    <span className="tabular-nums">{profileSummaries.length}</span>
                  </div>

                  <div className="max-h-64 space-y-1 overflow-y-auto">
                    {profileSummaries.map((item) => {
                      const isCurrent = item.profile.profile_id === activeProfileId;
                      return (
                        <button
                          key={item.profile.profile_id}
                          type="button"
                          onClick={() => {
                            setProfileMenuOpen(false);
                            if (!isCurrent) {
                              void setActiveProfileId(item.profile.profile_id);
                            }
                          }}
                          className={cn(
                            "flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left transition-colors",
                            isCurrent
                              ? "bg-amber-500/15 text-amber-800 dark:text-amber-200"
                              : "hover:bg-accent",
                          )}
                        >
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-1.5">
                              <span className="truncate text-xs font-bold text-foreground">
                                {item.profile.label}
                              </span>
                              {item.profile.region && (
                                <span className="rounded bg-muted px-1.5 py-0.2 text-[10px] font-medium text-muted-foreground">
                                  {item.profile.region}
                                </span>
                              )}
                            </div>
                            <div className="mt-0.5 flex items-center gap-2 text-[11px] text-muted-foreground tabular-nums">
                              {item.profile.uid && <span>UID {item.profile.uid}</span>}
                              <span>
                                {t("profiles.statsSummary", {
                                  pulls: item.total_pulls,
                                  s: item.s_count,
                                })}
                              </span>
                            </div>
                          </div>
                          {isCurrent && <Check className="h-4 w-4 shrink-0 text-amber-500" />}
                        </button>
                      );
                    })}
                  </div>

                  <div className="mt-2 border-t border-border pt-2">
                    <button
                      type="button"
                      onClick={() => {
                        setProfileMenuOpen(false);
                        setActiveTab("settings");
                      }}
                      className="flex w-full cursor-pointer items-center justify-center gap-1.5 rounded-lg bg-muted/70 px-2.5 py-1.5 text-xs font-semibold text-foreground transition-colors hover:bg-accent"
                    >
                      <Users className="h-3.5 w-3.5 text-amber-500" />
                      {t("profiles.manageProfiles")}
                    </button>
                  </div>
                </div>
              )}
            </div>

            <div ref={localeMenuRef} className="relative">
              <button
                type="button"
                title={t("settings.language")}
                onClick={() => setLocaleMenuOpen((v) => !v)}
                className="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
              >
                <Languages className="h-4 w-4" />
              </button>
              {localeMenuOpen && (
                <div className="absolute right-0 top-[calc(100%+6px)] z-50 flex min-w-[152px] flex-col gap-0.5 rounded-xl border border-border bg-card p-1.5 shadow-lg">
                  <button
                    type="button"
                    onClick={() => {
                      setLocaleMenuOpen(false);
                      setLocaleSetting("auto");
                    }}
                    className={cn(
                      "cursor-pointer rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors",
                      localeSetting === "auto"
                        ? "bg-amber-500/15 font-semibold text-amber-700 dark:text-amber-300"
                        : "font-medium text-foreground hover:bg-accent",
                    )}
                  >
                    {t("settings.languageAuto")}
                  </button>
                  {UI_LOCALES.map((item) => (
                    <button
                      key={item.code}
                      type="button"
                      onClick={() => {
                        setLocaleMenuOpen(false);
                        setLocaleSetting(item.code);
                      }}
                      className={cn(
                        "cursor-pointer rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors",
                        localeSetting === item.code
                          ? "bg-amber-500/15 font-semibold text-amber-700 dark:text-amber-300"
                          : "font-medium text-foreground hover:bg-accent",
                      )}
                    >
                      {item.label}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <button
              type="button"
              title={theme === "dark" ? t("settings.themeLight") : t("settings.themeDark")}
              onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
              className="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
            >
              {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </button>
          </div>
        </header>

        <main className="flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-[1180px]">
            {error && (
              <div className="mb-4 rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-2.5 text-xs text-red-500 dark:text-red-400">
                {error}
              </div>
            )}
            {activeTab === "dashboard" && <DashboardPage />}
            {activeTab === "import" && <ImportPage />}
            {activeTab === "history" && <HistoryPage />}
            {activeTab === "settings" && <SettingsPage />}
          </div>
        </main>
      </div>
    </div>
  );
}

export default App;
