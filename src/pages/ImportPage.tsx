import { FileJson, Film, ShieldCheck } from 'lucide-react'
import { useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { backendApi } from '@/api/bridge'
import { Button, Card } from '@/components/ui/primitives'
import { useVideoKeyframeExtractor } from '@/hooks/useVideoKeyframeExtractor'
import { useAppStore } from '@/stores/useAppStore'

export function ImportPage() {
  const { t } = useTranslation()
  const { activeProfileId, refreshActiveProfile } = useAppStore()
  const { extracting, progress, frames, extractFromFile } = useVideoKeyframeExtractor()
  const [statusMsg, setStatusMsg] = useState<string | null>(null)
  const jsonInputRef = useRef<HTMLInputElement | null>(null)
  const mediaInputRef = useRef<HTMLInputElement | null>(null)

  const handleJsonFiles = async (files: FileList | null) => {
    const file = files?.[0]
    if (!file) return
    const text = await file.text()
    try {
      const summary = await backendApi.importJsonContent(activeProfileId, text)
      setStatusMsg(
        t('import.importSuccess', {
          added: summary.total_added,
          dups: summary.total_duplicates,
          format: summary.detected_format,
        }),
      )
      await refreshActiveProfile()
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err))
    }
  }

  const handleMediaFiles = async (files: FileList | null) => {
    const file = files?.[0]
    if (!file) return
    if (file.type.startsWith('video/')) {
      await extractFromFile(file)
    }
  }

  return (
    <div className="space-y-5">
      <Card className="border-emerald-500/30 bg-emerald-500/5 p-4">
        <div className="flex items-start gap-3">
          <ShieldCheck className="mt-0.5 h-5 w-5 shrink-0 text-emerald-500" />
          <div>
            <h3 className="text-sm font-semibold text-emerald-500">{t('import.safetyTitle')}</h3>
            <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
              {t('import.safetyDesc')}
            </p>
          </div>
        </div>
      </Card>

      <div className="grid gap-4 md:grid-cols-2">
        <Card className="flex flex-col items-center justify-center gap-3 border-dashed p-8 text-center">
          <Film className="h-9 w-9 text-amber-500" />
          <p className="text-sm font-medium">{t('import.dropVideo')}</p>
          <p className="text-xs text-muted-foreground">{t('import.autoDetectHint')}</p>
          <input
            ref={mediaInputRef}
            type="file"
            accept="video/*,image/*"
            multiple
            className="hidden"
            onChange={(e) => void handleMediaFiles(e.target.files)}
          />
          <Button onClick={() => mediaInputRef.current?.click()} disabled={extracting}>
            {t('import.selectMedia')}
          </Button>
          {extracting && (
            <p className="text-xs text-muted-foreground">
              {t('import.extracting')} ({progress}%)
            </p>
          )}
          {!extracting && frames.length > 0 && (
            <p className="text-xs font-medium text-amber-500">
              {t('import.extractedCount', { count: frames.length })}
            </p>
          )}
        </Card>

        <Card className="flex flex-col items-center justify-center gap-3 border-dashed p-8 text-center">
          <FileJson className="h-9 w-9 text-violet-400" />
          <p className="text-sm font-medium">{t('import.dropJson')}</p>
          <input
            ref={jsonInputRef}
            type="file"
            accept=".json,application/json"
            className="hidden"
            onChange={(e) => void handleJsonFiles(e.target.files)}
          />
          <Button variant="secondary" onClick={() => jsonInputRef.current?.click()}>
            {t('import.selectJson')}
          </Button>
          {statusMsg && <p className="text-xs text-emerald-500">{statusMsg}</p>}
        </Card>
      </div>

      {frames.length > 0 && (
        <Card className="p-4">
          <div className="grid grid-cols-3 gap-3 md:grid-cols-5">
            {frames.slice(0, 10).map((f) => (
              <div key={f.timestampSec} className="overflow-hidden rounded-lg border border-border">
                <img src={f.dataUrl} alt={`${f.timestampSec}s`} className="aspect-video w-full object-cover" />
                <div className="bg-muted px-2 py-1 text-center font-mono text-[11px] text-muted-foreground">
                  {f.timestampSec}s
                </div>
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  )
}
