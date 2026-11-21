import { useTranslation } from 'react-i18next'
import { Button, Card } from '@/components/ui/primitives'
import { UI_LOCALES, type UiLocaleCode } from '@/locales/resources'
import { type OcrPreference, useAppStore } from '@/stores/useAppStore'

export function SettingsPage() {
  const { t } = useTranslation()
  const {
    localeSetting,
    setLocaleSetting,
    theme,
    setTheme,
    ocrPreference,
    setOcrPreference,
    appInfo,
    backups,
  } = useAppStore()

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

      <Card className="p-5">
        <h3 className="mb-3 text-sm font-semibold">{t('settings.ocrEngine')}</h3>
        <div className="flex flex-col gap-2">
          {(
            [
              ['tiny', 'settings.ocrTiny'],
              ['small', 'settings.ocrSmall'],
              ['native', 'settings.ocrNative'],
            ] as [OcrPreference, string][]
          ).map(([id, key]) => (
            <label
              key={id}
              className="flex cursor-pointer items-center gap-2.5 rounded-lg border border-border px-3 py-2 text-sm hover:bg-accent/50"
            >
              <input
                type="radio"
                name="ocrEngine"
                checked={ocrPreference === id}
                onChange={() => setOcrPreference(id)}
                className="accent-amber-500"
              />
              <span>{t(key)}</span>
            </label>
          ))}
        </div>
      </Card>

      <Card className="p-5">
        <h3 className="mb-2 text-sm font-semibold">{t('settings.dictPack')}</h3>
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
      </Card>

      <Card className="p-5">
        <h3 className="mb-2 text-sm font-semibold">{t('settings.backups')}</h3>
        {backups.length === 0 ? (
          <p className="text-xs text-muted-foreground">{t('settings.noBackups')}</p>
        ) : (
          <ul className="space-y-1 text-xs font-mono text-muted-foreground">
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
