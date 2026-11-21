import { useTranslation } from 'react-i18next'
import type { PoolGroup } from '@/api/bridge'
import { RarityPieChart } from '@/components/charts/RarityPieChart'
import { Badge, Button, Card } from '@/components/ui/primitives'
import { useAppStore } from '@/stores/useAppStore'

const POOLS: PoolGroup[] = [
  'limited_character',
  'standard_character',
  'arc_research',
  'mystery_box',
]

export function DashboardPage() {
  const { t } = useTranslation()
  const { activePool, setActivePool, overview, theme, itemNames } = useAppStore()
  const stats = overview?.pools[activePool]

  const hardPity = stats?.rule.hard_pity_s ?? 90
  const pityPct = Math.min(100, Math.round(((stats?.current_pity_s ?? 0) / hardPity) * 100))

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap gap-2">
        {POOLS.map((pg) => (
          <Button
            key={pg}
            size="sm"
            variant={activePool === pg ? 'default' : 'secondary'}
            onClick={() => setActivePool(pg)}
          >
            {t(`pools.${pg}`)}
          </Button>
        ))}
      </div>

      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <Card className="p-4">
          <div className="text-xs text-muted-foreground">{t('stats.totalPulls')}</div>
          <div className="mt-1 text-2xl font-bold">{stats?.total_pulls ?? 0}</div>
        </Card>
        <Card className="p-4">
          <div className="text-xs text-muted-foreground">{t('stats.currentPity')}</div>
          <div className="mt-1 flex items-baseline gap-1.5">
            <span className="text-2xl font-bold text-amber-500">{stats?.current_pity_s ?? 0}</span>
            <span className="text-xs text-muted-foreground">/ {hardPity}</span>
          </div>
          <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-muted">
            <div
              className="h-full rounded-full bg-amber-500 transition-all"
              style={{ width: `${pityPct}%` }}
            />
          </div>
        </Card>
        <Card className="p-4">
          <div className="text-xs text-muted-foreground">{t('stats.sCount')}</div>
          <div className="mt-1 text-2xl font-bold">{stats?.s_count ?? 0}</div>
        </Card>
        <Card className="p-4">
          <div className="text-xs text-muted-foreground">{t('stats.avgPerS')}</div>
          <div className="mt-1 text-2xl font-bold">
            {stats?.average_pulls_per_s ? stats.average_pulls_per_s.toFixed(1) : '—'}
          </div>
        </Card>
      </div>

      {activePool === 'arc_research' && stats && (
        <div className="grid grid-cols-2 gap-4">
          <Card className="p-4">
            <div className="text-xs text-muted-foreground">{t('stats.winRate25')}</div>
            <div className="mt-1 text-xl font-semibold">
              {stats.featured_win_rate !== undefined ? `${stats.featured_win_rate.toFixed(1)}%` : '—'}
            </div>
          </Card>
          <Card className="p-4">
            <div className="text-xs text-muted-foreground">{t('stats.guaranteedNext')}</div>
            <div className="mt-1 text-xl font-semibold">
              {stats.next_s_guaranteed_up ? t('stats.yes') : t('stats.no')}
            </div>
          </Card>
        </div>
      )}

      {(activePool === 'limited_character' || activePool === 'standard_character') && stats && (
        <div className="grid grid-cols-2 gap-4">
          <Card className="p-4">
            <div className="text-xs text-muted-foreground">{t('stats.excludedBonus')}</div>
            <div className="mt-1 text-xl font-semibold">{stats.excluded_bonus_count}</div>
          </Card>
          <Card className="p-4">
            <div className="text-xs text-muted-foreground">{t('stats.rollPoints')}</div>
            <div className="mt-1 text-xl font-semibold">{stats.total_roll_points}</div>
          </Card>
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        <Card className="p-5">
          <h3 className="mb-3 text-sm font-semibold">{t('stats.rarityBreakdown')}</h3>
          {stats && stats.total_pulls > 0 ? (
            <RarityPieChart
              sCount={stats.s_count}
              aCount={stats.a_count}
              bCount={stats.b_count}
              dark={theme === 'dark'}
            />
          ) : (
            <div className="flex h-56 items-center justify-center text-center text-sm text-muted-foreground">
              {t('stats.noData')}
            </div>
          )}
        </Card>

        <Card className="p-5">
          <h3 className="mb-3 text-sm font-semibold">{t('stats.sHistory')}</h3>
          {stats && stats.five_star_hits.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              {stats.five_star_hits.map((hit) => (
                <Badge key={hit.record_id} variant="s" className="px-3 py-1 text-xs">
                  <span>{itemNames[hit.item_id] || hit.raw_name || hit.item_id}</span>
                  <span className="font-mono font-bold">[{hit.pity_used}]</span>
                </Badge>
              ))}
            </div>
          ) : (
            <div className="flex h-56 items-center justify-center text-center text-sm text-muted-foreground">
              {t('stats.noData')}
            </div>
          )}
        </Card>
      </div>
    </div>
  )
}
