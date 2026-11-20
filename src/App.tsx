import {
  BarChart3,
  CheckSquare,
  Download,
  History,
  Settings,
  ShieldCheck,
} from 'lucide-react'
import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge } from '@/components/ui/primitives'
import { cn } from '@/lib/utils'
import { DashboardPage } from '@/pages/DashboardPage'
import { HistoryPage } from '@/pages/HistoryPage'
import { ImportPage } from '@/pages/ImportPage'
import { ReviewPage } from '@/pages/ReviewPage'
import { SettingsPage } from '@/pages/SettingsPage'
import { type NavTab, useAppStore } from '@/stores/useAppStore'

const NAV_ITEMS: { id: NavTab; icon: typeof BarChart3 }[] = [
  { id: 'dashboard', icon: BarChart3 },
  { id: 'import', icon: Download },
  { id: 'review', icon: CheckSquare },
  { id: 'history', icon: History },
  { id: 'settings', icon: Settings },
]

export function App() {
  const { t } = useTranslation()
  const { activeTab, setActiveTab, bootstrap, error } = useAppStore()

  useEffect(() => {
    void bootstrap()
  }, [bootstrap])

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <aside className="flex w-56 shrink-0 flex-col border-r border-border bg-card p-4">
        <div className="mb-6">
          <div className="flex items-center gap-2">
            <span className="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-amber-500/15 font-bold text-amber-500">
              N
            </span>
            <div className="min-w-0">
              <h1 className="truncate text-sm font-bold">{t('app.title')}</h1>
              <p className="truncate text-[11px] text-muted-foreground">{t('app.subtitle')}</p>
            </div>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1">
          {NAV_ITEMS.map(({ id, icon: Icon }) => (
            <button
              key={id}
              type="button"
              onClick={() => setActiveTab(id)}
              className={cn(
                'flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors cursor-pointer',
                activeTab === id
                  ? 'bg-primary/15 text-primary'
                  : 'text-muted-foreground hover:bg-accent hover:text-foreground',
              )}
            >
              <Icon className="h-4 w-4" />
              <span>{t(`nav.${id}`)}</span>
            </button>
          ))}
        </nav>

        <div className="mt-4 pt-3 border-t border-border">
          <Badge variant="safe" className="w-full justify-center py-1 text-[11px]">
            <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
            <span className="truncate">{t('app.safeBadge')}</span>
          </Badge>
        </div>
      </aside>

      <main className="flex-1 overflow-y-auto p-6">
        {error && (
          <div className="mb-4 rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-2 text-xs text-red-400">
            {error}
          </div>
        )}
        {activeTab === 'dashboard' && <DashboardPage />}
        {activeTab === 'import' && <ImportPage />}
        {activeTab === 'review' && <ReviewPage />}
        {activeTab === 'history' && <HistoryPage />}
        {activeTab === 'settings' && <SettingsPage />}
      </main>
    </div>
  )
}

export default App
