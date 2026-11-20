import { CheckCircle2 } from 'lucide-react'
import { useTranslation } from 'react-i18next'
import { Card } from '@/components/ui/primitives'

export function ReviewPage() {
  const { t } = useTranslation()

  return (
    <Card className="flex min-h-[360px] flex-col items-center justify-center gap-3 p-8 text-center">
      <CheckCircle2 className="h-10 w-10 text-emerald-500" />
      <h2 className="text-base font-semibold">{t('review.title')}</h2>
      <p className="text-sm text-foreground">{t('review.empty')}</p>
      <p className="max-w-md text-xs text-muted-foreground">{t('review.hint')}</p>
    </Card>
  )
}
