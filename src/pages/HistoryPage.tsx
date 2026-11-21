import { Download } from "lucide-react";
import { useTranslation } from "react-i18next";
import { type PoolGroup, backendApi, isTauriRuntime } from "@/api/bridge";
import { RecordsTable } from "@/components/table/RecordsTable";
import { Button } from "@/components/ui/primitives";
import { useAppStore } from "@/stores/useAppStore";

const POOLS: PoolGroup[] = [
  "limited_character",
  "standard_character",
  "arc_research",
  "mystery_box",
];

export function HistoryPage() {
  const { t } = useTranslation();
  const { activePool, setActivePool, activeProfileId, locale, recordsByPool } = useAppStore();
  const records = recordsByPool[activePool] ?? [];

  const handleExport = async (format: "xlsx" | "json" | "csv") => {
    if (!isTauriRuntime()) return;
    const { save } = await import("@tauri-apps/plugin-dialog");
    const outPath = await save({
      defaultPath: `nte-gacha-${activeProfileId}.${format}`,
      filters: [{ name: format.toUpperCase(), extensions: [format] }],
    });
    if (outPath) {
      await backendApi.exportProfileFile(activeProfileId, format, locale, outPath);
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-2">
          {POOLS.map((pg) => (
            <Button
              key={pg}
              size="sm"
              variant={activePool === pg ? "default" : "secondary"}
              onClick={() => setActivePool(pg)}
            >
              {t(`pools.${pg}`)} ({recordsByPool[pg]?.length ?? 0})
            </Button>
          ))}
        </div>

        <div className="flex gap-2">
          <Button size="sm" variant="outline" onClick={() => void handleExport("xlsx")}>
            <Download className="h-3.5 w-3.5" />
            {t("history.exportXlsx")}
          </Button>
          <Button size="sm" variant="outline" onClick={() => void handleExport("json")}>
            {t("history.exportJson")}
          </Button>
          <Button size="sm" variant="outline" onClick={() => void handleExport("csv")}>
            {t("history.exportCsv")}
          </Button>
        </div>
      </div>

      <RecordsTable records={records} />
    </div>
  );
}
