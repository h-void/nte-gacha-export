import { PieChart } from 'echarts/charts'
import { LegendComponent, TooltipComponent } from 'echarts/components'
import * as echarts from 'echarts/core'
import { CanvasRenderer } from 'echarts/renderers'
import { useEffect, useRef } from 'react'

echarts.use([PieChart, TooltipComponent, LegendComponent, CanvasRenderer])

interface RarityPieChartProps {
  sCount: number
  aCount: number
  bCount: number
  dark: boolean
}

export function RarityPieChart({ sCount, aCount, bCount, dark }: RarityPieChartProps) {
  const containerRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    const el = containerRef.current
    if (!el) return
    const chart = echarts.init(el)
    const textColor = dark ? '#cbd5e1' : '#334155'

    chart.setOption({
      tooltip: { trigger: 'item', formatter: '{b}: {c} ({d}%)' },
      legend: {
        bottom: 0,
        textStyle: { color: textColor, fontSize: 12 },
      },
      series: [
        {
          type: 'pie',
          radius: ['48%', '74%'],
          avoidLabelOverlap: true,
          itemStyle: { borderRadius: 6, borderColor: dark ? '#121826' : '#ffffff', borderWidth: 2 },
          label: { show: false },
          data: [
            { value: sCount, name: 'S-Class', itemStyle: { color: '#f59e0b' } },
            { value: aCount, name: 'A-Class', itemStyle: { color: '#8b5cf6' } },
            { value: bCount, name: 'B-Class', itemStyle: { color: '#38bdf8' } },
          ],
        },
      ],
    })

    const ro = new ResizeObserver(() => chart.resize())
    ro.observe(el)
    return () => {
      ro.disconnect()
      chart.dispose()
    }
  }, [sCount, aCount, bCount, dark])

  return <div ref={containerRef} className="h-56 w-full" />
}
