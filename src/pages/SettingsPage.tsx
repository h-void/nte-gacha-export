import { FolderOpen, RefreshCw } from 'lucide-react'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { backendApi, isTauriRuntime } from '@/api/bridge'
import { Badge, Button, Card } from '@/components/ui/primitives'
import { UI_LOCALES, type UiLocaleCode } from '@/locales/resources'
import { useAppStore } from '@/stores/useAppStore'

const DICT_URL_STORAGE_KEY = 'nte-dict-pack-url'

export function SettingsPage() {
  const { t } = useTranslation()
  const {
    localeSetting,
    setLocaleSetting,
    theme,
    setTheme,
    appInfo,
    backups,
    reloadDictionary,
  } = useAppStore()

  const [dictUrl, setDictUrl] = useState<string>(() => {
    if (typeof window !== 'undefined') {
      return window.localStorage.getItem(DICT_URL_STORAGE_KEY) || ''
    }
    return ''
  })
  const [dictBusy, setDictBusy] = useState(false)
  const [dictStatus, setDictStatus] = useState<string | null>(null)
  const [dictError, setDictError] = useState<string | null>(null)

  const handleSaveUrl = (value: string) => {
    setDictUrl(value)
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(DICT_URL_STORAGE_KEY, value)
    }
  }

  const handleUpdateOnline = async () => {
    setDictBusy(true)
    setDictError(null)
    setDictStatus(null)
    try {
      const targetUrl = dictUrl.trim() || appInfo?.default_dict_url
      const res = await backendApi.updateDictPackOnline(targetUrl, false)
      await reloadDictionary()
      if (res.already_up_to_date) {
        setDictStatus(t('settings.dictUpToDate', { version: res.pack_version }))
      } else {
        setDictStatus(
          t('settings.dictUpdated', {
            version: res.pack_version,
            count: res.item_count,
            backfilled: res.backfilled_records,
          }),
        )
      }
    } catch (err) {
      setDictError(err instanceof Error ? err.message : String(err))
    } finally {
      setDictBusy(false)
    }
  }

  const handleImportLocalDir = async () => {
    setDictError(null)
    setDictStatus(null)
    if (!isTauriRuntime()) {
      setDictError(t('settings.dictDesktopOnly'))
      return
    }
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({ directory: true, multiple: false })
      if (!selected || Array.isArray(selected)) return
      setDictBusy(true)
      const res = await backendApi.importDictPackDir(selected)
      await reloadDictionary()
      setDictStatus(
        t('settings.dictUpdated', {
          version: res.pack_version,
          count: res.item_count,
          backfilled: res.backfilled_records,
        }),
      )
    } catch (err) {
      setDictError(err instanceof Error ? err.message : String(err))
    } finally {
      setDictBusy(false)
    }
  }

  return (
    <div className="space-y-4">
      <Card className="p-5">
        <h3 className="mb-3 text-sm font-semibold">{t('settings.language')}</h3>
        <div className="flex flex-wrap gap-2">
          <Button
            size="sm"
            variant={localeSetting === 'auto' ? 'default' : 'secondary'}
            onClick={() => setLocaleSetting('auto')}
          >
            {t('settings.languageAuto')}
          </Button>
          {UI_LOCALES.map((item) => (
            <Button
              key={item.code}
              size="sm"
              variant={localeSetting === item.code ? 'default' : 'secondary'}
              onClick={() => setLocaleSetting(item.code as UiLocaleCode)}
            >
              {item.label}
            </Button>
          ))}
        </div>
      </Card>

      <Card className="p-5">
        <h3 className="mb-3 text-sm font-semibold">{t('settings.theme')}</h3>
        <div className="flex gap-2">
          <Button
            size="sm"
            variant={theme === 'dark' ? 'default' : 'secondary'}
            onClick={() => setTheme('dark')}
          >
            {t('settings.themeDark')}
          </Button>
          <Button
            size="sm"
            variant={theme === 'light' ? 'default' : 'secondary'}
            onClick={() => setTheme('light')}
          >
            {t('settings.themeLight')}
          </Button>
        </div>
      </Card>

      <Card className="space-y-3 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t('settings.dictPack')}</h3>
          {appInfo && (
            <Badge variant={appInfo.dict_origin === 'local_hot_update' ? 'safe' : 'default'}>
              {appInfo.dict_origin === 'local_hot_update'
                ? t('settings.dictOriginHot')
                : t('settings.dictOriginBundled')}
            </Badge>
          )}
        </div>
        {appInfo && (
          <p className="text-xs text-muted-foreground">
            {t('settings.dictMeta', {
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
            placeholder={appInfo?.default_dict_url || 'https://...'}
            className="w-full rounded-lg border border-border bg-background px-3 py-1.5 font-mono text-xs outline-none focus:border-amber-500"
          />
          <div className="flex flex-wrap gap-2">
            <Button size="sm" onClick={() => void handleUpdateOnline()} disabled={dictBusy}>
              <RefreshCw className={`h-3.5 w-3.5 ${dictBusy ? 'animate-spin' : ''}`} />
              {dictBusy ? t('settings.dictUpdating') : t('settings.dictUpdateOnline')}
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={() => void handleImportLocalDir()}
              disabled={dictBusy}
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {t('settings.dictImportLocal')}
            </Button>
          </div>
        </div>

        {dictStatus && <p className="text-xs text-emerald-500">{dictStatus}</p>}
        {dictError && <p className="text-xs text-red-400">{dictError}</p>}
      </Card>

      <Card className="p-5">
        <h3 className="mb-2 text-sm font-semibold">{t('settings.backups')}</h3>
        {backups.length === 0 ? (
          <p className="text-xs text-muted-foreground">{t('settings.noBackups')}</p>
        ) : (
          <ul className="space-y-1 font-mono text-xs text-muted-foreground">
            {backups.map((b) => (
              <li key={b.filename} className="flex justify-between">
                <span>{b.filename}</span>
                <span>{(b.size_bytes / 1024).toFixed(1)} KB</span>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  )
}
