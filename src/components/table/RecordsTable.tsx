import {
  createColumnHelper,
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  useReactTable,
} from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { GachaRecord } from '@/api/bridge'
import { Badge } from '@/components/ui/primitives'

import { useAppStore } from '@/stores/useAppStore'

const columnHelper = createColumnHelper<GachaRecord>()

export function RecordsTable({ records }: { records: GachaRecord[] }) {
  const { t } = useTranslation()
  const itemNames = useAppStore((s) => s.itemNames)
  const [globalFilter, setGlobalFilter] = useState('')
  const parentRef = useRef<HTMLDivElement | null>(null)

  const columns = useMemo(
    () => [
      columnHelper.accessor('obtained_at', {
        header: () => t('history.colTime'),
        cell: (info) => <span className="font-mono text-xs text-muted-foreground">{info.getValue()}</span>,
      }),
      columnHelper.accessor(
        (row) => itemNames[row.item_id] || row.raw_name || row.item_id,
        {
          id: 'item_display',
          header: () => t('history.colItem'),
          cell: (info) => <span className="font-medium text-foreground">{info.getValue()}</span>,
        },
      ),
      columnHelper.accessor('rarity', {
        header: () => t('history.colRarity'),
        cell: (info) => {
          const val = info.getValue()
          const variant = val === 'S' ? 's' : val === 'A' ? 'a' : val === 'B' ? 'b' : 'default'
          return <Badge variant={variant}>{val}</Badge>
        },
      }),
      columnHelper.accessor('roll_type', {
        header: () => t('history.colRoll'),
        cell: (info) => {
          const pts = info.row.original.roll_points
          return (
            <span className="text-xs text-muted-foreground">
              {pts ? `🎲 ${pts}` : info.getValue()}
            </span>
          )
        },
      }),
      columnHelper.accessor('counts_as_pull', {
        header: () => t('history.colPull'),
        cell: (info) => (
          <span className="text-xs">{info.getValue() ? '✓' : '—'}</span>
        ),
      }),
    ],
    [t, itemNames],
  )

  const table = useReactTable({
    data: records,
    columns,
    state: { globalFilter },
    onGlobalFilterChange: setGlobalFilter,
    getCoreRowModel: getCoreRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
  })

  const { rows } = table.getRowModel()
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 40,
    overscan: 12,
  })

  return (
    <div className="space-y-3">
      <input
        type="text"
        value={globalFilter}
        onChange={(e) => setGlobalFilter(e.target.value)}
        placeholder={t('history.searchPlaceholder')}
        className="w-full max-w-sm rounded-lg border border-border bg-background px-3 py-1.5 text-sm outline-none focus:border-amber-500"
      />

      <div className="overflow-hidden rounded-xl border border-border bg-card">
        <div className="grid grid-cols-[170px_1fr_90px_120px_80px] border-b border-border bg-muted/60 px-4 py-2 text-xs font-medium text-muted-foreground">
          {table.getHeaderGroups()[0]?.headers.map((header) => (
            <div key={header.id}>
              {flexRender(header.column.columnDef.header, header.getContext())}
            </div>
          ))}
        </div>

        <div ref={parentRef} className="h-[460px] overflow-auto">
          {rows.length === 0 ? (
            <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
              {t('stats.noData')}
            </div>
          ) : (
            <div
              className="relative w-full"
              style={{ height: `${virtualizer.getTotalSize()}px` }}
            >
              {virtualizer.getVirtualItems().map((vRow) => {
                const row = rows[vRow.index]
                return (
                  <div
                    key={row.id}
                    className="absolute left-0 top-0 grid w-full grid-cols-[170px_1fr_90px_120px_80px] items-center border-b border-border/50 px-4 text-sm hover:bg-accent/50"
                    style={{
                      height: `${vRow.size}px`,
                      transform: `translateY(${vRow.start}px)`,
                    }}
                  >
                    {row.getVisibleCells().map((cell) => (
                      <div key={cell.id} className="truncate pr-2">
                        {flexRender(cell.column.columnDef.cell, cell.getContext())}
                      </div>
                    ))}
                  </div>
                )
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  )
}
