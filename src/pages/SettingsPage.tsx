import {
  Archive,
  Check,
  Edit3,
  FolderOpen,
  Plus,
  RefreshCw,
  RotateCcw,
  Trash2,
  Users,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type BackupEntry, type ProfileMeta, backendApi, isTauriRuntime } from "@/api/bridge";
import { Badge, Button, Card } from "@/components/ui/primitives";
import { formatBackupStamp, slugifyProfileId } from "@/lib/analytics";
import { cn } from "@/lib/utils";
import { UI_LOCALES } from "@/locales/resources";
import { useAppStore } from "@/stores/useAppStore";

const DICT_URL_STORAGE_KEY = "nte-dict-pack-url";

export function SettingsPage() {
  const { t } = useTranslation();
  const {
    localeSetting,
    setLocaleSetting,
    theme,
    setTheme,
    appInfo,
    profileSummaries,
    activeProfileId,
    setActiveProfileId,
    backups,
    allBackups,
    reloadDictionary,
    createProfile,
    updateProfile,
    deleteProfile,
    createManualBackup,
    restoreBackup,
    deleteBackup,
  } = useAppStore();

  const [dictUrl, setDictUrl] = useState<string>(() => {
    if (typeof window !== "undefined") {
      return window.localStorage.getItem(DICT_URL_STORAGE_KEY) || "";
    }
    return "";
  });
  const [dictBusy, setDictBusy] = useState(false);
  const [dictStatus, setDictStatus] = useState<string | null>(null);
  const [dictError, setDictError] = useState<string | null>(null);

  // Profile management state
  const [creatingProfile, setCreatingProfile] = useState(false);
  const [newLabel, setNewLabel] = useState("");
  const [newUid, setNewUid] = useState("");
  const [newRegion, setNewRegion] = useState("CN");
  const [newTz, setNewTz] = useState("+08:00");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editLabel, setEditLabel] = useState("");
  const [editUid, setEditUid] = useState("");
  const [editRegion, setEditRegion] = useState("");
  const [editTz, setEditTz] = useState("+08:00");
  const [confirmDeleteProfileId, setConfirmDeleteProfileId] = useState<string | null>(null);
  const [profileBusy, setProfileBusy] = useState(false);
  const [profileStatus, setProfileStatus] = useState<string | null>(null);
  const [profileError, setProfileError] = useState<string | null>(null);

  // Backup restore state
  const [backupScope, setBackupScope] = useState<"active" | "all">("all");
  const [confirmRestoreFile, setConfirmRestoreFile] = useState<string | null>(null);
  const [confirmDeleteBackupFile, setConfirmDeleteBackupFile] = useState<string | null>(null);
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupStatus, setBackupStatus] = useState<string | null>(null);
  const [backupError, setBackupError] = useState<string | null>(null);

  const visibleBackups = backupScope === "active" ? backups : allBackups;

  const handleSaveUrl = (value: string) => {
    setDictUrl(value);
    if (typeof window !== "undefined") {
      window.localStorage.setItem(DICT_URL_STORAGE_KEY, value);
    }
  };

  const handleUpdateOnline = async () => {
    setDictBusy(true);
    setDictError(null);
    setDictStatus(null);
    try {
      const targetUrl = dictUrl.trim() || appInfo?.default_dict_url;
      const res = await backendApi.updateDictPackOnline(targetUrl, false);
      await reloadDictionary();
      if (res.already_up_to_date) {
        setDictStatus(t("settings.dictUpToDate", { version: res.pack_version }));
      } else {
        setDictStatus(
          t("settings.dictUpdated", {
            version: res.pack_version,
            count: res.item_count,
            backfilled: res.backfilled_records,
          }),
        );
      }
    } catch (err) {
      setDictError(err instanceof Error ? err.message : String(err));
    } finally {
      setDictBusy(false);
    }
  };

  const handleImportLocalDir = async () => {
    setDictError(null);
    setDictStatus(null);
    if (!isTauriRuntime()) {
      setDictError(t("settings.dictDesktopOnly"));
      return;
    }
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({ directory: true, multiple: false });
      if (!selected || Array.isArray(selected)) return;
      setDictBusy(true);
      const res = await backendApi.importDictPackDir(selected);
      await reloadDictionary();
      setDictStatus(
        t("settings.dictUpdated", {
          version: res.pack_version,
          count: res.item_count,
          backfilled: res.backfilled_records,
        }),
      );
    } catch (err) {
      setDictError(err instanceof Error ? err.message : String(err));
    } finally {
      setDictBusy(false);
    }
  };

  const handleCreateProfile = async () => {
    const label = newLabel.trim();
    if (!label) return;
    setProfileBusy(true);
    setProfileError(null);
    setProfileStatus(null);
    try {
      const existingIds = profileSummaries.map((s) => s.profile.profile_id);
      const uid = newUid.trim() || undefined;
      const region = newRegion.trim() || undefined;
      const profileId = slugifyProfileId(label, uid, existingIds);
      const created = await createProfile({
        profile_id: profileId,
        label,
        uid,
        region,
        timezone_offset: newTz.trim() || "+08:00",
      });
      setNewLabel("");
      setNewUid("");
      setCreatingProfile(false);
      setProfileStatus(t("profiles.created", { label: created.label }));
    } catch (err) {
      setProfileError(err instanceof Error ? err.message : String(err));
    } finally {
      setProfileBusy(false);
    }
  };

  const startEditing = (meta: ProfileMeta) => {
    setEditingId(meta.profile_id);
    setEditLabel(meta.label);
    setEditUid(meta.uid ?? "");
    setEditRegion(meta.region ?? "");
    setEditTz(meta.timezone_offset || "+08:00");
    setConfirmDeleteProfileId(null);
  };

  const handleSaveEdit = async (profileId: string) => {
    const label = editLabel.trim();
    if (!label) return;
    setProfileBusy(true);
    setProfileError(null);
    setProfileStatus(null);
    try {
      const updated = await updateProfile({
        profile_id: profileId,
        label,
        uid: editUid.trim() || undefined,
        region: editRegion.trim() || undefined,
        timezone_offset: editTz.trim() || "+08:00",
      });
      setEditingId(null);
      setProfileStatus(t("profiles.updated", { label: updated.label }));
    } catch (err) {
      setProfileError(err instanceof Error ? err.message : String(err));
    } finally {
      setProfileBusy(false);
    }
  };

  const handleDeleteProfile = async (profileId: string) => {
    setProfileBusy(true);
    setProfileError(null);
    setProfileStatus(null);
    try {
      await deleteProfile(profileId);
      setConfirmDeleteProfileId(null);
      setProfileStatus(t("profiles.deleted"));
    } catch (err) {
      setProfileError(err instanceof Error ? err.message : String(err));
    } finally {
      setProfileBusy(false);
    }
  };

  const handleCreateSnapshot = async () => {
    setBackupBusy(true);
    setBackupError(null);
    setBackupStatus(null);
    try {
      await createManualBackup(activeProfileId);
      setBackupStatus(t("backups.snapshotCreated"));
    } catch (err) {
      setBackupError(err instanceof Error ? err.message : String(err));
    } finally {
      setBackupBusy(false);
    }
  };

  const handleRestoreBackup = async (entry: BackupEntry) => {
    setBackupBusy(true);
    setBackupError(null);
    setBackupStatus(null);
    try {
      const restored = await restoreBackup(entry.filename);
      setConfirmRestoreFile(null);
      setBackupStatus(
        t("backups.restored", {
          label: restored.label || restored.profile_id,
          pulls: entry.total_pulls,
        }),
      );
    } catch (err) {
      setBackupError(err instanceof Error ? err.message : String(err));
    } finally {
      setBackupBusy(false);
    }
  };

  const handleDeleteBackup = async (filename: string) => {
    setBackupBusy(true);
    setBackupError(null);
    setBackupStatus(null);
    try {
      await deleteBackup(filename);
      setConfirmDeleteBackupFile(null);
      setBackupStatus(t("backups.deleted"));
    } catch (err) {
      setBackupError(err instanceof Error ? err.message : String(err));
    } finally {
      setBackupBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      {/* Multi-Account Profile Manager */}
      <Card className="space-y-3 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Users className="h-4 w-4 text-amber-500" />
            <h3 className="text-sm font-semibold">{t("settings.profiles")}</h3>
            <span className="rounded-full bg-muted px-2 py-0.5 text-[11px] font-semibold text-muted-foreground tabular-nums">
              {profileSummaries.length}
            </span>
          </div>
          <Button
            size="sm"
            variant={creatingProfile ? "secondary" : "default"}
            onClick={() => {
              setCreatingProfile((v) => !v);
              setProfileError(null);
              setProfileStatus(null);
            }}
          >
            <Plus className="h-3.5 w-3.5" />
            {t("profiles.newProfile")}
          </Button>
        </div>

        {creatingProfile && (
          <div className="rounded-xl border border-amber-500/35 bg-muted/40 p-3.5 space-y-3">
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              <label className="space-y-1 text-xs">
                <span className="font-medium text-muted-foreground">{t("profiles.label")}</span>
                <input
                  type="text"
                  value={newLabel}
                  onChange={(e) => setNewLabel(e.target.value)}
                  placeholder={t("profiles.labelPlaceholder")}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs outline-none focus:border-amber-500"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="font-medium text-muted-foreground">{t("profiles.uid")}</span>
                <input
                  type="text"
                  value={newUid}
                  onChange={(e) => setNewUid(e.target.value)}
                  placeholder={t("profiles.uidPlaceholder")}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="font-medium text-muted-foreground">{t("profiles.region")}</span>
                <input
                  type="text"
                  value={newRegion}
                  onChange={(e) => setNewRegion(e.target.value)}
                  placeholder={t("profiles.regionPlaceholder")}
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs outline-none focus:border-amber-500"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="font-medium text-muted-foreground">{t("profiles.timezone")}</span>
                <input
                  type="text"
                  value={newTz}
                  onChange={(e) => setNewTz(e.target.value)}
                  placeholder="+08:00"
                  className="w-full rounded-lg border border-border bg-background px-2.5 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
                />
              </label>
            </div>
            <div className="flex items-center gap-2">
              <Button
                size="sm"
                disabled={profileBusy || !newLabel.trim()}
                onClick={() => void handleCreateProfile()}
              >
                <Check className="h-3.5 w-3.5" />
                {t("profiles.create")}
              </Button>
              <Button size="sm" variant="ghost" onClick={() => setCreatingProfile(false)}>
                {t("profiles.cancel")}
              </Button>
            </div>
          </div>
        )}

        <div className="space-y-2">
          {profileSummaries.map((item) => {
            const p = item.profile;
            const isCurrent = p.profile_id === activeProfileId;
            const isEditing = editingId === p.profile_id;
            const isConfirmDelete = confirmDeleteProfileId === p.profile_id;

            return (
              <div
                key={p.profile_id}
                className={cn(
                  "rounded-xl border p-3 transition-colors",
                  isCurrent
                    ? "border-amber-500/50 bg-amber-500/6"
                    : "border-border bg-background/60",
                )}
              >
                {isEditing ? (
                  <div className="space-y-2.5">
                    <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
                      <input
                        type="text"
                        value={editLabel}
                        onChange={(e) => setEditLabel(e.target.value)}
                        placeholder={t("profiles.labelPlaceholder")}
                        className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs outline-none focus:border-amber-500"
                      />
                      <input
                        type="text"
                        value={editUid}
                        onChange={(e) => setEditUid(e.target.value)}
                        placeholder={t("profiles.uidPlaceholder")}
                        className="rounded-lg border border-border bg-background px-2.5 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
                      />
                      <input
                        type="text"
                        value={editRegion}
                        onChange={(e) => setEditRegion(e.target.value)}
                        placeholder={t("profiles.regionPlaceholder")}
                        className="rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs outline-none focus:border-amber-500"
                      />
                      <input
                        type="text"
                        value={editTz}
                        onChange={(e) => setEditTz(e.target.value)}
                        placeholder="+08:00"
                        className="rounded-lg border border-border bg-background px-2.5 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
                      />
                    </div>
                    <div className="flex items-center gap-2">
                      <Button
                        size="sm"
                        disabled={profileBusy || !editLabel.trim()}
                        onClick={() => void handleSaveEdit(p.profile_id)}
                      >
                        <Check className="h-3.5 w-3.5" />
                        {t("profiles.save")}
                      </Button>
                      <Button size="sm" variant="ghost" onClick={() => setEditingId(null)}>
                        {t("profiles.cancel")}
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="text-sm font-bold text-foreground">{p.label}</span>
                        {isCurrent && <Badge variant="s">{t("profiles.active")}</Badge>}
                        {p.region && <Badge variant="default">{p.region}</Badge>}
                        <span className="font-mono text-[11px] text-muted-foreground">
                          #{p.profile_id}
                        </span>
                      </div>
                      <div className="mt-1 flex flex-wrap items-center gap-2.5 text-xs text-muted-foreground tabular-nums">
                        {p.uid && <span className="font-mono">UID {p.uid}</span>}
                        <span>
                          {t("profiles.statsSummary", {
                            pulls: item.total_pulls,
                            s: item.s_count,
                          })}
                        </span>
                        <span>UTC{p.timezone_offset}</span>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      {!isCurrent && (
                        <Button
                          size="sm"
                          variant="secondary"
                          disabled={profileBusy}
                          onClick={() => void setActiveProfileId(p.profile_id)}
                        >
                          {t("profiles.switch")}
                        </Button>
                      )}
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={profileBusy}
                        onClick={() => startEditing(p)}
                      >
                        <Edit3 className="h-3.5 w-3.5" />
                        {t("profiles.edit")}
                      </Button>
                      {isConfirmDelete ? (
                        <div className="flex items-center gap-1.5">
                          <Button
                            size="sm"
                            disabled={profileBusy}
                            onClick={() => void handleDeleteProfile(p.profile_id)}
                            className="bg-rose-600 text-white hover:bg-rose-700"
                          >
                            {t("profiles.confirmDelete")}
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => setConfirmDeleteProfileId(null)}
                          >
                            {t("profiles.cancel")}
                          </Button>
                        </div>
                      ) : (
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={profileBusy}
                          onClick={() => {
                            setConfirmDeleteProfileId(p.profile_id);
                            setEditingId(null);
                          }}
                          className="text-rose-500 hover:bg-rose-500/10 hover:text-rose-500"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          {t("profiles.delete")}
                        </Button>
                      )}
                    </div>
                  </div>
                )}
                {isConfirmDelete && (
                  <p className="mt-2 text-[11px] text-amber-600 dark:text-amber-400">
                    {t("profiles.deleteHint")}
                  </p>
                )}
              </div>
            );
          })}
        </div>

        {profileStatus && <p className="text-xs text-emerald-500">{profileStatus}</p>}
        {profileError && <p className="text-xs text-rose-500">{profileError}</p>}
      </Card>

      {/* Backups & One-Click Restore */}
      <Card className="space-y-3 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Archive className="h-4 w-4 text-amber-500" />
            <h3 className="text-sm font-semibold">{t("settings.backups")}</h3>
            <span className="rounded-full bg-muted px-2 py-0.5 text-[11px] font-semibold text-muted-foreground tabular-nums">
              {visibleBackups.length}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-lg border border-border bg-muted/60 p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setBackupScope("active")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  backupScope === "active"
                    ? "bg-card text-foreground shadow-xs"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("backups.filterActive")}
              </button>
              <button
                type="button"
                onClick={() => setBackupScope("all")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  backupScope === "all"
                    ? "bg-card text-foreground shadow-xs"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("backups.filterAll")}
              </button>
            </div>

            <Button
              size="sm"
              variant="outline"
              disabled={backupBusy}
              onClick={() => void handleCreateSnapshot()}
            >
              <Plus className="h-3.5 w-3.5" />
              {t("backups.createSnapshot")}
            </Button>
          </div>
        </div>

        <p className="text-[11px] text-muted-foreground">{t("backups.restoreHint")}</p>

        {visibleBackups.length === 0 ? (
          <p className="rounded-xl bg-muted/50 px-4 py-5 text-center text-xs text-muted-foreground">
            {t("settings.noBackups")}
          </p>
        ) : (
          <div className="max-h-80 space-y-2 overflow-y-auto pr-1">
            {visibleBackups.map((b) => {
              const isConfirmRestore = confirmRestoreFile === b.filename;
              const isConfirmDel = confirmDeleteBackupFile === b.filename;
              const kindBadge =
                b.kind === "manual"
                  ? { text: t("backups.kindManual"), variant: "safe" as const }
                  : b.kind === "deleted"
                    ? { text: t("backups.kindDeleted"), variant: "a" as const }
                    : { text: t("backups.kindAuto"), variant: "default" as const };

              return (
                <div
                  key={b.filename}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-background/60 px-3.5 py-2.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant={kindBadge.variant}>{kindBadge.text}</Badge>
                      <span className="text-xs font-bold text-foreground">
                        {b.label || b.profile_id}
                      </span>
                      {b.uid && (
                        <span className="font-mono text-[11px] text-muted-foreground">
                          UID {b.uid}
                        </span>
                      )}
                      <span className="text-[11px] font-semibold text-amber-600 dark:text-amber-400 tabular-nums">
                        {t("backups.metaStats", { pulls: b.total_pulls, s: b.s_count })}
                      </span>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-2 font-mono text-[11px] text-muted-foreground tabular-nums">
                      <span>{formatBackupStamp(b.created_at)}</span>
                      <span>·</span>
                      <span>{(b.size_bytes / 1024).toFixed(1)} KB</span>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    {isConfirmRestore ? (
                      <>
                        <Button
                          size="sm"
                          disabled={backupBusy}
                          onClick={() => void handleRestoreBackup(b)}
                        >
                          <RotateCcw className="h-3.5 w-3.5" />
                          {t("backups.confirmRestore")}
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => setConfirmRestoreFile(null)}
                        >
                          {t("profiles.cancel")}
                        </Button>
                      </>
                    ) : (
                      <Button
                        size="sm"
                        variant="secondary"
                        disabled={backupBusy}
                        onClick={() => {
                          setConfirmRestoreFile(b.filename);
                          setConfirmDeleteBackupFile(null);
                        }}
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        {t("backups.restore")}
                      </Button>
                    )}

                    {isConfirmDel ? (
                      <>
                        <Button
                          size="sm"
                          disabled={backupBusy}
                          onClick={() => void handleDeleteBackup(b.filename)}
                          className="bg-rose-600 text-white hover:bg-rose-700"
                        >
                          {t("backups.confirmDelete")}
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => setConfirmDeleteBackupFile(null)}
                        >
                          {t("profiles.cancel")}
                        </Button>
                      </>
                    ) : (
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={backupBusy}
                        onClick={() => {
                          setConfirmDeleteBackupFile(b.filename);
                          setConfirmRestoreFile(null);
                        }}
                        className="text-muted-foreground hover:text-rose-500"
                        title={t("backups.delete")}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {backupStatus && <p className="text-xs text-emerald-500">{backupStatus}</p>}
        {backupError && <p className="text-xs text-rose-500">{backupError}</p>}
      </Card>

      {/* Language */}
      <Card className="p-5">
        <h3 className="mb-3 text-sm font-semibold">{t("settings.language")}</h3>
        <div className="flex flex-wrap gap-2">
          <Button
            size="sm"
            variant={localeSetting === "auto" ? "default" : "secondary"}
            onClick={() => setLocaleSetting("auto")}
          >
            {t("settings.languageAuto")}
          </Button>
          {UI_LOCALES.map((item) => (
            <Button
              key={item.code}
              size="sm"
              variant={localeSetting === item.code ? "default" : "secondary"}
              onClick={() => setLocaleSetting(item.code)}
            >
              {item.label}
            </Button>
          ))}
        </div>
      </Card>

      {/* Appearance */}
      <Card className="p-5">
        <h3 className="mb-3 text-sm font-semibold">{t("settings.theme")}</h3>
        <div className="flex gap-2">
          <Button
            size="sm"
            variant={theme === "dark" ? "default" : "secondary"}
            onClick={() => setTheme("dark")}
          >
            {t("settings.themeDark")}
          </Button>
          <Button
            size="sm"
            variant={theme === "light" ? "default" : "secondary"}
            onClick={() => setTheme("light")}
          >
            {t("settings.themeLight")}
          </Button>
        </div>
      </Card>

      {/* Dictionary Pack */}
      <Card className="space-y-3 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t("settings.dictPack")}</h3>
          {appInfo && (
            <Badge variant={appInfo.dict_origin === "local_hot_update" ? "safe" : "default"}>
              {appInfo.dict_origin === "local_hot_update"
                ? t("settings.dictOriginHot")
                : t("settings.dictOriginBundled")}
            </Badge>
          )}
        </div>
        {appInfo && (
          <p className="text-xs text-muted-foreground">
            {t("settings.dictMeta", {
              version: appInfo.dict_manifest.pack_version,
              game: appInfo.dict_manifest.game_version,
              count: appInfo.dict_manifest.item_count,
              locales: appInfo.dict_manifest.locales.length,
            })}
          </p>
        )}

        <div className="space-y-2">
          <input
            type="url"
            value={dictUrl}
            onChange={(e) => handleSaveUrl(e.target.value)}
            placeholder={appInfo?.default_dict_url || "https://..."}
            className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
          />
          <div className="flex flex-wrap gap-2">
            <Button size="sm" onClick={() => void handleUpdateOnline()} disabled={dictBusy}>
              <RefreshCw className={`h-3.5 w-3.5 ${dictBusy ? "animate-spin" : ""}`} />
              {dictBusy ? t("settings.dictUpdating") : t("settings.dictUpdateOnline")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={() => void handleImportLocalDir()}
              disabled={dictBusy}
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {t("settings.dictImportLocal")}
            </Button>
          </div>
        </div>

        {dictStatus && <p className="text-xs text-emerald-500">{dictStatus}</p>}
        {dictError && <p className="text-xs text-red-400">{dictError}</p>}
      </Card>
    </div>
  );
}
