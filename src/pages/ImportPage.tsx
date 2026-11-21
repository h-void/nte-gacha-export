import { Check, Copy, FileCode2, FileJson, ShieldCheck, Terminal } from "lucide-react";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { type PcapImportSummary, backendApi, isTauriRuntime } from "@/api/bridge";
import { Button, Card } from "@/components/ui/primitives";
import { useAppStore } from "@/stores/useAppStore";

const PKTMON_COMMANDS = `# 1. Log into the game first, then open Admin PowerShell / CMD (zero third-party driver)
pktmon filter remove
pktmon filter add -t UDP

# 2. Start capture, flip through in-game history pages, then stop
pktmon start --capture --comp nics --pkt-size 0 -f nte.etl
# ... flip through gacha history pages in NTE ...
pktmon stop

# 3. Convert to standard .pcapng, clean filter, and import offline
pktmon etl2pcap nte.etl --out nte.pcapng
pktmon filter remove`;

const TCPDUMP_COMMANDS = `# macOS / Linux / Router (capture UDP traffic to .pcapng)
tcpdump -i any udp -w nte.pcapng
# Open in-game history pages, press Ctrl+C, then drop nte.pcapng here`;

export function ImportPage() {
  const { t } = useTranslation();
  const { activeProfileId, refreshActiveProfile } = useAppStore();
  const [busy, setBusy] = useState(false);
  const [pcapReport, setPcapReport] = useState<PcapImportSummary | null>(null);
  const [jsonStatus, setJsonStatus] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [guideTab, setGuideTab] = useState<"pktmon" | "tcpdump">("pktmon");
  const [copied, setCopied] = useState(false);

  const jsonInputRef = useRef<HTMLInputElement | null>(null);
  const pcapInputRef = useRef<HTMLInputElement | null>(null);

  const handleSelectPcapNative = async () => {
    setErrorMsg(null);
    if (!isTauriRuntime()) {
      pcapInputRef.current?.click();
      return;
    }
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [{ name: "Packet Capture", extensions: ["pcapng", "pcap"] }],
      });
      if (!selected || Array.isArray(selected)) return;
      setBusy(true);
      const summary = await backendApi.importPcapFile(activeProfileId, selected);
      setPcapReport(summary);
      await refreshActiveProfile();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handlePcapBrowserFiles = async (files: FileList | null) => {
    const file = files?.[0];
    if (!file) return;
    setErrorMsg(null);
    setBusy(true);
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      const summary = await backendApi.importPcapBytes(activeProfileId, buf);
      setPcapReport(summary);
      await refreshActiveProfile();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleJsonFiles = async (files: FileList | null) => {
    const file = files?.[0];
    if (!file) return;
    setErrorMsg(null);
    try {
      const text = await file.text();
      const summary = await backendApi.importJsonContent(activeProfileId, text);
      setJsonStatus(
        t("import.importSuccess", {
          added: summary.total_added,
          dups: summary.total_duplicates,
          format: summary.detected_format,
        }),
      );
      await refreshActiveProfile();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopyGuide = async () => {
    const snippet = guideTab === "pktmon" ? PKTMON_COMMANDS : TCPDUMP_COMMANDS;
    await navigator.clipboard.writeText(snippet);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="space-y-5">
      <Card className="border-emerald-500/30 bg-emerald-500/5 p-4">
        <div className="flex items-start gap-3">
          <ShieldCheck className="mt-0.5 h-5 w-5 shrink-0 text-emerald-500" />
          <div>
            <h3 className="text-sm font-semibold text-emerald-500">{t("import.safetyTitle")}</h3>
            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
              {t("import.safetyDesc")}
            </p>
          </div>
        </div>
      </Card>

      {errorMsg && (
        <div className="rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-2 text-xs text-red-400">
          {errorMsg}
        </div>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        <Card className="flex flex-col items-center justify-center gap-3 border-dashed p-8 text-center">
          <FileCode2 className="h-9 w-9 text-amber-500" />
          <p className="text-sm font-medium">{t("import.dropPcap")}</p>
          <p className="text-xs text-muted-foreground">{t("import.pcapHint")}</p>
          <input
            ref={pcapInputRef}
            type="file"
            accept=".pcapng,.pcap"
            className="hidden"
            onChange={(e) => void handlePcapBrowserFiles(e.target.files)}
          />
          <Button onClick={() => void handleSelectPcapNative()} disabled={busy}>
            {busy ? t("import.decodingPcap") : t("import.selectPcap")}
          </Button>
          {pcapReport && (
            <div className="mt-2 w-full rounded-lg border border-border bg-muted/40 p-3 text-left text-xs">
              <p className="font-medium text-emerald-500">
                {t("import.pcapSuccess", {
                  added: pcapReport.total_added,
                  dups: pcapReport.total_duplicates,
                  format: pcapReport.capture_format.toUpperCase(),
                  packets: pcapReport.total_packets,
                  udp: pcapReport.udp_datagrams,
                })}
              </p>
              {pcapReport.warnings.length > 0 && (
                <p className="mt-1 font-mono text-[11px] text-amber-400">
                  {pcapReport.warnings.join(", ")}
                </p>
              )}
            </div>
          )}
        </Card>

        <Card className="flex flex-col items-center justify-center gap-3 border-dashed p-8 text-center">
          <FileJson className="h-9 w-9 text-violet-400" />
          <p className="text-sm font-medium">{t("import.dropJson")}</p>
          <p className="text-xs text-muted-foreground">{t("import.jsonHint")}</p>
          <input
            ref={jsonInputRef}
            type="file"
            accept=".json,application/json"
            className="hidden"
            onChange={(e) => void handleJsonFiles(e.target.files)}
          />
          <Button variant="secondary" onClick={() => jsonInputRef.current?.click()}>
            {t("import.selectJson")}
          </Button>
          {jsonStatus && <p className="text-xs text-emerald-500">{jsonStatus}</p>}
        </Card>
      </div>

      <Card className="p-5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Terminal className="h-4 w-4 text-amber-500" />
            <h3 className="text-sm font-semibold">{t("import.guideTitle")}</h3>
          </div>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant={guideTab === "pktmon" ? "default" : "secondary"}
              onClick={() => setGuideTab("pktmon")}
            >
              Windows (pktmon)
            </Button>
            <Button
              size="sm"
              variant={guideTab === "tcpdump" ? "default" : "secondary"}
              onClick={() => setGuideTab("tcpdump")}
            >
              macOS / Linux / Router
            </Button>
            <Button size="sm" variant="outline" onClick={() => void handleCopyGuide()}>
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
            </Button>
          </div>
        </div>
        <pre className="overflow-x-auto rounded-lg bg-muted/60 p-3 font-mono text-xs leading-relaxed text-foreground">
          {guideTab === "pktmon" ? PKTMON_COMMANDS : TCPDUMP_COMMANDS}
        </pre>
      </Card>
    </div>
  );
}
