import { Check, Copy, Download, Image as ImageIcon, Loader2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  type PoolGroup,
  type ProfileMeta,
  type ProfileOverview,
  backendApi,
  isTauriRuntime,
} from "@/api/bridge";
import { Button } from "@/components/ui/primitives";
import { type ShareScope, renderShareCardPng } from "@/lib/shareCard";
import { cn } from "@/lib/utils";
import type { ThemeMode } from "@/stores/useAppStore";

interface ShareCardModalProps {
  profile: ProfileMeta;
  overview: ProfileOverview;
  activePool: PoolGroup;
  initialTheme: ThemeMode;
  itemNames: Record<string, string>;
  bannerNames: Record<string, string>;
  itemIcons: Record<string, string>;
  onClose: () => void;
}

export function ShareCardModal({
  profile,
  overview,
  activePool,
  initialTheme,
  itemNames,
  bannerNames,
  itemIcons,
  onClose,
}: ShareCardModalProps) {
  const { t, i18n } = useTranslation();
  const [scope, setScope] = useState<ShareScope>("pool");
  const [cardTheme, setCardTheme] = useState<ThemeMode>(initialTheme);
  const [maskUidDigits, setMaskUidDigits] = useState(true);
  const [includePhases, setIncludePhases] = useState(true);
  const [saving, setSaving] = useState(false);
  const [copied, setCopied] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const renderKey = `${profile.profile_id}|${profile.label}|${profile.uid ?? ""}|${activePool}|${scope}|${cardTheme}|${String(maskUidDigits)}|${String(includePhases)}|${i18n.language}|${overview.total_pulls}|${Object.keys(itemIcons).length}`;
  const [rendered, setRendered] = useState<{ key: string; url: string } | null>(null);
  const previewUrl = rendered?.key === renderKey ? rendered.url : null;
  const rendering = previewUrl === null;

  useEffect(() => {
    let cancelled = false;
    void renderShareCardPng({
      profile,
      overview,
      activePool,
      scope,
      theme: cardTheme,
      maskUidDigits,
      includePhases,
      itemNames,
      bannerNames,
      itemIcons,
      t,
    })
      .then((url) => {
        if (!cancelled) {
          setRendered({ key: renderKey, url });
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [
    renderKey,
    profile,
    overview,
    activePool,
    scope,
    cardTheme,
    maskUidDigits,
    includePhases,
    itemNames,
    bannerNames,
    itemIcons,
    t,
  ]);

  const handleSavePng = async () => {
    if (!previewUrl) return;
    setSaving(true);
    setStatus(null);
    setError(null);
    const slug = scope === "pool" ? activePool : "overview";
    const defaultName = `nte-gacha-${profile.profile_id}-${slug}-${new Date().toISOString().slice(0, 10)}.png`;
    try {
      if (isTauriRuntime()) {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const outPath = await save({
          defaultPath: defaultName,
          filters: [{ name: "PNG Image", extensions: ["png"] }],
        });
        if (!outPath) return;
        await backendApi.saveShareImage(previewUrl, outPath);
        setStatus(t("share.savedSuccess"));
      } else {
        const a = document.createElement("a");
        a.href = previewUrl;
        a.download = defaultName;
        a.click();
        setStatus(t("share.savedSuccess"));
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleCopyImage = async () => {
    if (!previewUrl) return;
    setStatus(null);
    setError(null);
    try {
      if (typeof ClipboardItem === "undefined" || !navigator.clipboard?.write) {
        setError(t("share.copyUnsupported"));
        return;
      }
      const res = await fetch(previewUrl);
      const blob = await res.blob();
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setError(t("share.copyUnsupported"));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
    >
      <div className="flex max-h-[92vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-border bg-card shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-border px-5 py-3.5">
          <div className="flex items-center gap-2">
            <ImageIcon className="h-4 w-4 text-amber-500" />
            <h3 className="text-sm font-bold text-foreground">{t("share.title")}</h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t("share.close")}
            className="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Options Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border bg-muted/40 px-5 py-3">
          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-lg border border-border bg-card p-0.5 text-xs">
              <button
                type="button"
                onClick={() => setScope("pool")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  scope === "pool"
                    ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("share.scopePool")}
              </button>
              <button
                type="button"
                onClick={() => setScope("overview")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  scope === "overview"
                    ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("share.scopeOverview")}
              </button>
            </div>

            <div className="inline-flex rounded-lg border border-border bg-card p-0.5 text-xs">
              <button
                type="button"
                onClick={() => setCardTheme("dark")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  cardTheme === "dark"
                    ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("share.themeDark")}
              </button>
              <button
                type="button"
                onClick={() => setCardTheme("light")}
                className={cn(
                  "cursor-pointer rounded-md px-2.5 py-1 font-semibold transition-colors",
                  cardTheme === "light"
                    ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {t("share.themeLight")}
              </button>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-3 text-xs">
            <label className="inline-flex cursor-pointer items-center gap-1.5 font-medium text-foreground">
              <input
                type="checkbox"
                checked={maskUidDigits}
                onChange={(e) => setMaskUidDigits(e.target.checked)}
                className="accent-amber-500"
              />
              {t("share.maskUid")}
            </label>
            {scope === "pool" && (
              <label className="inline-flex cursor-pointer items-center gap-1.5 font-medium text-foreground">
                <input
                  type="checkbox"
                  checked={includePhases}
                  onChange={(e) => setIncludePhases(e.target.checked)}
                  className="accent-amber-500"
                />
                {t("share.includePhases")}
              </label>
            )}
          </div>
        </div>

        {/* Preview Area */}
        <div className="flex-1 overflow-y-auto bg-muted/30 p-5">
          {rendering ? (
            <div className="flex h-64 flex-col items-center justify-center gap-2 text-xs text-muted-foreground">
              <Loader2 className="h-5 w-5 animate-spin text-amber-500" />
              <span>{t("share.rendering")}</span>
            </div>
          ) : (
            <div className="mx-auto max-w-[760px]">
              <img
                src={previewUrl}
                alt={t("share.title")}
                className="w-full rounded-xl border border-border shadow-md"
              />
            </div>
          )}
        </div>

        {/* Footer Actions */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-5 py-3">
          <div className="text-xs">
            {status && <span className="text-emerald-500">{status}</span>}
            {error && <span className="text-rose-500">{error}</span>}
          </div>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={rendering || saving}
              onClick={() => void handleCopyImage()}
            >
              {copied ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" />
              ) : (
                <Copy className="h-3.5 w-3.5" />
              )}
              {copied ? t("share.copied") : t("share.copyImage")}
            </Button>
            <Button size="sm" disabled={rendering || saving} onClick={() => void handleSavePng()}>
              <Download className="h-3.5 w-3.5" />
              {saving ? t("share.saving") : t("share.savePng")}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
