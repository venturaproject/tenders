import NotificationList from '@/components/notification/notification-list'
import { useI18n } from '@/i18n/context'

export default function NotificationsPage() {
  const { t } = useI18n()
  return (
    <main className="min-h-screen bg-[#f7f8fa] px-6 pb-16 pt-10 text-[#17211f]">
      <div className="mx-auto max-w-7xl">
        <p className="text-xs font-semibold uppercase tracking-[0.15em] text-[#698078]">{t('tenders.workspace')}</p>
        <h1 className="mb-6 mt-2 text-3xl font-semibold tracking-tight">{t('tenders.alerts')}</h1>
        <NotificationList />
      </div>
    </main>
  )
}
