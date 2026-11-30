import { useEffect, useState } from 'react'
import { Link } from 'react-router-dom'
import { ArrowRight, Bell, BriefcaseBusiness, Building2, CalendarClock, RefreshCw, Search } from 'lucide-react'
import { Bar, BarChart, CartesianGrid, XAxis } from 'recharts'
import { MetricStatCard } from '@/components/metric-stat-card'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Button } from '@/components/ui/button'
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from '@/components/ui/chart'
import { useI18n } from '@/i18n/context'
import { notificationsApi, type NotificationRecord } from '@/services/notifications-api'
import { savedSearchesApi, type SavedTenderSearch } from '@/services/saved-searches-api'
import { tendersApi } from '@/services/tenders-api'
import { notificationHeading, notificationMessage } from '@/lib/notification-format'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { toast } from 'sonner'

type Tender = {
  source_id: string
  tender_key?: string
  title?: string
  expediente?: string
  contracting_authority?: string
  detail_url?: string
  amount_without_vat_eur?: number
  source: string
  source_name?: string
}
type Overview = {
  total: number
  last_7_days: number
  last_30_days: number
  daily: { date: string; count: number }[]
  sources: { source: string; source_name?: string; count: number }[]
}
type Notice = NotificationRecord

export default function TendersHome() {
  const { t, currentLang } = useI18n()
  const [overview, setOverview] = useState<Overview | null>(null)
  const [searches, setSearches] = useState<SavedTenderSearch[]>([])
  const [notices, setNotices] = useState<Notice[]>([])
  const [recent, setRecent] = useState<Tender[]>([])
  const [overviewLoading, setOverviewLoading] = useState(true)
  const [searchesLoading, setSearchesLoading] = useState(true)
  const [noticesLoading, setNoticesLoading] = useState(true)
  const [recentLoading, setRecentLoading] = useState(true)
  const [syncDialogOpen, setSyncDialogOpen] = useState(false)
  const [syncing, setSyncing] = useState(false)
  const locale = currentLang === 'es' ? 'es-ES' : 'en-US'

  useEffect(() => {
    let active = true
    void tendersApi.overview<Overview>()
      .then((metrics) => { if (active) setOverview(metrics) })
      .catch(() => {})
      .finally(() => { if (active) setOverviewLoading(false) })
    void savedSearchesApi.list()
      .then((saved) => { if (active) setSearches(saved) })
      .catch(() => {})
      .finally(() => { if (active) setSearchesLoading(false) })
    void notificationsApi.list()
      .then((notifications) => { if (active) setNotices(notifications) })
      .catch(() => {})
      .finally(() => { if (active) setNoticesLoading(false) })
    void tendersApi.recent<{ items: Tender[] }>()
      .then((tenders) => { if (active) setRecent(tenders.items) })
      .catch(() => {})
      .finally(() => { if (active) setRecentLoading(false) })
    return () => { active = false }
  }, [])

  const number = (value?: number) => value == null ? '—' : new Intl.NumberFormat(locale).format(value)
  const daily = overview?.daily ?? []
  const sources = overview?.sources ?? []
  const maxSource = Math.max(1, ...sources.map((item) => item.count))
  const activityConfig = {
    count: { label: t('tenders.chart_tenders'), color: 'hsl(var(--chart-1))' },
  } satisfies ChartConfig
  const activityData = daily.map((day) => ({
    ...day,
    label: new Date(`${day.date}T12:00:00`).toLocaleDateString(locale, { weekday: 'short', day: 'numeric' }),
  }))

  async function runTenderSync() {
    setSyncing(true)
    try {
      await tendersApi.requestManualSync()
      toast.success(t('tenders.sync_manual_queued'))
      setSyncDialogOpen(false)
    } catch {
      toast.error(t('tenders.sync_manual_error'))
    } finally {
      setSyncing(false)
    }
  }

  return (
    <main className="space-y-4 px-4 py-6">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">{t('tenders.dashboard_title')}</h1>
          <p className="mt-1 text-sm text-muted-foreground">{t('tenders.dashboard_subtitle')}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => setSyncDialogOpen(true)}><RefreshCw className="mr-2 size-4" />{t('tenders.sync_manual_button')}</Button>
          <Button asChild><Link to="/admin/tenders">{t('tenders.search_button')}<ArrowRight className="ml-2 size-4" /></Link></Button>
        </div>
      </div>
      <Dialog open={syncDialogOpen} onOpenChange={(open) => { if (!syncing) setSyncDialogOpen(open) }}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t('tenders.sync_manual_title')}</DialogTitle>
            <DialogDescription>{t('tenders.sync_manual_description')}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setSyncDialogOpen(false)} disabled={syncing}>{t('cancel')}</Button>
            <Button onClick={() => void runTenderSync()} disabled={syncing}>
              <RefreshCw className={`mr-2 size-4 ${syncing ? 'animate-spin' : ''}`} />
              {syncing ? t('tenders.sync_manual_running') : t('tenders.sync_manual_confirm')}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <MetricStatCard
          title={t('tenders.metric_total')}
          value={overviewLoading ? '—' : number(overview?.total)}
          subtitle={t('tenders.metric_total_hint')}
          icon={BriefcaseBusiness}
          sparklineColor="#6366f1"
          sparklineData={daily.length ? daily.map((day) => day.count) : [0, 0]}
          tooltip={t('tenders.metric_total_hint')}
        />
        <MetricStatCard
          title={t('tenders.metric_week')}
          value={overviewLoading ? '—' : number(overview?.last_7_days)}
          subtitle={t('tenders.metric_week_hint')}
          icon={CalendarClock}
          sparklineColor="#10b981"
          sparklineData={daily.length ? daily.map((day) => day.count) : [0, 0]}
          tooltip={t('tenders.metric_week_hint')}
        />
        <MetricStatCard
          title={t('tenders.nav_saved')}
          value={searchesLoading ? '—' : number(searches.length)}
          subtitle={t('tenders.metric_saved_hint')}
          icon={Search}
          sparklineColor="#f59e0b"
          sparklineData={[searches.length, searches.length]}
          tooltip={t('tenders.metric_saved_hint')}
        />
        <MetricStatCard
          title={t('tenders.alerts')}
          value={noticesLoading ? '—' : number(notices.filter((notice) => !notice.read_at).length)}
          subtitle={t('tenders.metric_alerts_hint')}
          icon={Bell}
          sparklineColor="#3b82f6"
          sparklineData={[notices.filter((notice) => !notice.read_at).length, notices.length]}
          tooltip={t('tenders.metric_alerts_hint')}
        />
      </div>

      <div className="grid gap-4 lg:grid-cols-7">
        <Card className="lg:col-span-4">
          <CardHeader>
            <CardTitle>{t('tenders.module_activity')}</CardTitle>
            <CardDescription>{t('tenders.module_activity_hint')}</CardDescription>
          </CardHeader>
          <CardContent>
            {overviewLoading ? (
              <div className="h-52 animate-pulse rounded-md bg-muted/40" />
            ) : activityData.length ? (
              <ChartContainer config={activityConfig} className="h-52 w-full">
                <BarChart accessibilityLayer data={activityData} margin={{ left: 0, right: 8, top: 8 }}>
                  <CartesianGrid vertical={false} />
                  <XAxis dataKey="label" tickLine={false} axisLine={false} tickMargin={8} />
                  <ChartTooltip cursor={false} content={<ChartTooltipContent indicator="dot" />} />
                  <Bar dataKey="count" fill="var(--color-count)" radius={[4, 4, 0, 0]} />
                </BarChart>
              </ChartContainer>
            ) : <div className="flex h-52 items-center justify-center text-sm text-muted-foreground">{t('tenders.module_no_data')}</div>}
          </CardContent>
        </Card>

        <Card className="lg:col-span-3">
          <CardHeader>
            <CardTitle>{t('tenders.module_sources')}</CardTitle>
            <CardDescription>{t('tenders.module_sources_hint')}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-5">
            {overviewLoading ? <div className="space-y-5">{[0, 1].map((item) => <div key={item} className="space-y-2"><div className="h-4 animate-pulse rounded bg-muted/40" /><div className="h-2 animate-pulse rounded bg-muted/40" /></div>)}</div> : sources.map((source) => (
              <div key={source.source} className="space-y-2">
                <div className="flex justify-between gap-3 text-sm">
                  <span className="flex items-center gap-2"><Building2 className="size-4 text-muted-foreground" />{source.source === 'aggregated' ? t('tenders.aggregated') : source.source === 'placsp' ? 'PLACSP' : source.source_name || source.source}</span>
                  <span className="tabular-nums text-muted-foreground">{number(source.count)}</span>
                </div>
                <div className="h-2 rounded bg-muted"><div className="h-2 rounded bg-primary" style={{ width: `${(source.count / maxSource) * 100}%` }} /></div>
              </div>
            ))}
            {!overviewLoading && !sources.length && <p className="text-sm text-muted-foreground">{t('tenders.module_no_data')}</p>}
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-7">
        <Card className="lg:col-span-4">
          <CardHeader className="flex flex-row items-center justify-between space-y-0">
            <div><CardTitle>{t('tenders.module_recent')}</CardTitle><CardDescription>{t('tenders.module_recent_hint')}</CardDescription></div>
            <Button asChild variant="outline" size="sm"><Link to="/admin/tenders">{t('tenders.view_all')}</Link></Button>
          </CardHeader>
          <CardContent className="space-y-1">
            {recentLoading ? <div className="space-y-4 py-2">{[0, 1, 2, 3].map((item) => <div key={item} className="h-10 animate-pulse rounded bg-muted/40" />)}</div> : recent.map((tender) => (
              <div key={tender.tender_key ?? tender.source_id} className="flex items-start justify-between gap-4 border-b py-3 last:border-0">
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">{tender.title || t('tenders.no_title')}</p>
                  <p className="mt-1 truncate text-xs text-muted-foreground">{tender.contracting_authority || tender.expediente || t('tenders.no_authority')}</p>
                </div>
                <div className="shrink-0 text-right">
                  <p className="text-sm font-medium">{tender.amount_without_vat_eur == null ? '—' : `${number(tender.amount_without_vat_eur)} €`}</p>
                   <p className="text-xs text-muted-foreground">{tender.source === 'aggregated' ? t('tenders.aggregated') : tender.source === 'placsp' ? 'PLACSP' : tender.source_name || tender.source}</p>
                </div>
              </div>
            ))}
            {!recentLoading && !recent.length && <p className="py-8 text-center text-sm text-muted-foreground">{t('tenders.module_no_data')}</p>}
          </CardContent>
        </Card>

        <div className="space-y-4 lg:col-span-3">
          <Card>
            <CardHeader className="flex flex-row items-center justify-between space-y-0">
              <div><CardTitle>{t('tenders.nav_saved')}</CardTitle><CardDescription>{t('tenders.metric_saved_hint')}</CardDescription></div>
              <Button asChild variant="ghost" size="sm"><Link to="/admin/saved-searches">{t('tenders.view_all')}</Link></Button>
            </CardHeader>
            <CardContent className="space-y-3">
              {searchesLoading ? <div className="space-y-3">{[0, 1, 2].map((item) => <div key={item} className="h-4 animate-pulse rounded bg-muted/40" />)}</div> : searches.slice(0, 3).map((search) => (
                <div key={search.id} className="flex items-center justify-between gap-3 text-sm">
                  <span className="truncate font-medium">{search.name}</span>
                  <span className="shrink-0 text-xs text-muted-foreground">{search.alerts_enabled ? t('tenders.saved_alerts_on') : t('tenders.saved_alerts_off')}</span>
                </div>
              ))}
              {!searchesLoading && !searches.length && <p className="text-sm text-muted-foreground">{t('tenders.saved_empty_title')}</p>}
            </CardContent>
          </Card>
          <Card>
            <CardHeader className="flex flex-row items-center justify-between space-y-0">
              <div><CardTitle>{t('tenders.alerts')}</CardTitle><CardDescription>{t('tenders.module_alerts_hint')}</CardDescription></div>
              <Button asChild variant="ghost" size="sm"><Link to="/admin/notifications">{t('tenders.view_all')}</Link></Button>
            </CardHeader>
            <CardContent className="space-y-3">
              {noticesLoading ? <div className="space-y-3">{[0, 1, 2].map((item) => <div key={item} className="h-10 animate-pulse rounded bg-muted/40" />)}</div> : notices.slice(0, 3).map((notice) => (
                <div key={notice.id} className="border-b pb-2 last:border-0 last:pb-0">
                  <p className="truncate text-sm font-medium">{notificationHeading(notice, t)}</p>
                  {notice.notification_data?.kind === 'tender_match' && <p className="mt-1 truncate text-xs text-muted-foreground">{notice.title}</p>}
                  <p className="mt-1 line-clamp-2 text-xs text-muted-foreground">{notificationMessage(notice, t)}</p>
                </div>
              ))}
              {!noticesLoading && !notices.length && <p className="text-sm text-muted-foreground">{t('no_notifications_yet')}</p>}
            </CardContent>
          </Card>
        </div>
      </div>
    </main>
  )
}
