import { useEffect, useState } from 'react'
import { endOfMonth, format, startOfMonth, startOfWeek, startOfYear, subDays } from 'date-fns'
import { enUS, es } from 'date-fns/locale'
import type { DateRange } from 'react-day-picker'
import { ArrowUpRight, BookmarkPlus, CalendarDays, ChevronDown, CircleHelp, Download, ExternalLink, FileSearch, MoreVertical, SlidersHorizontal } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { DataTablePagination } from '@/components/data-table/data-table-pagination'
import { BulkSelectionBar } from '@/components/data-table/bulk-selection-bar'
import { Checkbox } from '@/components/ui/checkbox'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { tendersApi } from '@/services/tenders-api'
import { toast } from 'sonner'
import { useI18n } from '@/i18n/context'
import { savedSearchesApi } from '@/services/saved-searches-api'
import { env } from '@/config/env'

const topics = [
  { id: 'web', query: 'Desarrollo web', key: 'tenders.topic_web' },
  { id: 'software', query: 'Software', key: 'tenders.topic_software' },
  { id: 'ai', query: 'Inteligencia artificial', key: 'tenders.topic_ai' },
]

function defaultPublicationRange(): DateRange | undefined {
  const today = new Date()
  switch (env.TENDERS_DEFAULT_PERIOD) {
    case 'last7':
      return { from: subDays(today, 6), to: today }
    case 'week':
      return { from: startOfWeek(today, { weekStartsOn: 1 }), to: today }
    case 'year':
      return { from: startOfYear(today), to: today }
    case 'all':
      return undefined
    case 'month':
    default:
      return { from: startOfMonth(today), to: endOfMonth(today) }
  }
}

type Tender = {
  source_id: string
  tender_key?: string
  expediente?: string
  title?: string
  contracting_authority?: string
  detail_url?: string
  amount_without_vat_eur?: number
  amount_with_vat_eur?: number
  submission_deadline?: string
  source: string
  source_name?: string
  submission_details?: string
  planned_duration?: string
  planned_start_date?: string
  planned_end_date?: string
  extension_details?: string
  payment_details?: string
  awarding_criteria?: { description?: string; kind?: string; weight?: number }[]
  documents?: { name?: string; url?: string; hash?: string; document_type: string }[]
}

export default function TendersDashboard() {
  const { t, currentLang } = useI18n()
  const dateLocale = currentLang === 'es' ? es : enUS
  const [dateRange, setDateRange] = useState<DateRange | undefined>(defaultPublicationRange)
  const [calendarOpen, setCalendarOpen] = useState(false)
  const [limit, setLimit] = useState(String(env.TENDERS_DEFAULT_MAX_AMOUNT))
  const [selectedTopics, setSelectedTopics] = useState<string[]>([])
  const [queryOverride, setQueryOverride] = useState('')
  const [searched, setSearched] = useState(false)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [results, setResults] = useState<Tender[]>([])
  const [total, setTotal] = useState(0)
  const [pageIndex, setPageIndex] = useState(0)
  const [pageSize, setPageSize] = useState(10)
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set())
  const [exporting, setExporting] = useState(false)
  const [saveMessage, setSaveMessage] = useState('')
  const [saveDialogOpen, setSaveDialogOpen] = useState(false)
  const [saveName, setSaveName] = useState('')
  const [alertsEnabled, setAlertsEnabled] = useState(true)
  const [savingSearch, setSavingSearch] = useState(false)
  const [detailTender, setDetailTender] = useState<Tender | null>(null)

  useEffect(() => {
    const params = new URLSearchParams(window.location.search)
    const from = params.get('published_from')
    const to = params.get('published_to')
    if (from || to) {
      setDateRange({ from: from ? new Date(`${from}T12:00:00`) : undefined, to: to ? new Date(`${to}T12:00:00`) : undefined })
    } else {
      const defaultRange = defaultPublicationRange()
      if (defaultRange?.from) params.set('published_from', format(defaultRange.from, 'yyyy-MM-dd'))
      if (defaultRange?.to) params.set('published_to', format(defaultRange.to, 'yyyy-MM-dd'))
    }
    if (params.has('max_amount')) {
      setLimit(params.get('max_amount') || '')
    } else {
      params.set('max_amount', String(env.TENDERS_DEFAULT_MAX_AMOUNT))
    }
    if (params.has('q')) {
      const query = params.get('q') || ''
      const matchingTopics = topics.filter(({ query: topicQuery }) => query.toLocaleLowerCase().includes(topicQuery.toLocaleLowerCase()))
      setSelectedTopics(matchingTopics.map(({ id }) => id))
      if (!matchingTopics.length) setQueryOverride(query)
    }
    params.set('limit', String(pageSize))
    params.set('offset', '0')
    setSearched(true)
    setLoading(true)
    tendersApi.search<{ items: Tender[]; total: number }>(params)
      .then((payload) => { setResults(payload.items); setTotal(payload.total) })
      .catch((cause: unknown) => setError(cause instanceof Error ? cause.message : t('tenders.search_error')))
      .finally(() => setLoading(false))
  // Load a saved search from its URL once on mount.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  function applyDatePreset(preset: 'last7' | 'thisWeek' | 'thisMonth' | 'thisYear') {
    const today = new Date()
    const range = {
      last7: { from: subDays(today, 6), to: today },
      thisWeek: { from: startOfWeek(today, { weekStartsOn: 1 }), to: today },
      thisMonth: { from: startOfMonth(today), to: endOfMonth(today) },
      thisYear: { from: startOfYear(today), to: today },
    }[preset]
    setDateRange(range)
    setCalendarOpen(false)
  }

  function toggleTopic(topic: string) {
    setQueryOverride('')
    setSelectedTopics((current) =>
      current.includes(topic) ? current.filter((item) => item !== topic) : [...current, topic],
    )
  }

  async function searchTenders(targetPage = 0, targetPageSize = pageSize) {
    setSearched(true)
    setPageIndex(targetPage)
    if (targetPage === 0) setSelectedIds(new Set())
    setLoading(true)
    setError('')
    const params = new URLSearchParams()
    if (dateRange?.from) params.set('published_from', format(dateRange.from, 'yyyy-MM-dd'))
    if (dateRange?.to) params.set('published_to', format(dateRange.to, 'yyyy-MM-dd'))
    if (limit) params.set('max_amount', limit)
    const query = queryOverride || topics.filter(({ id }) => selectedTopics.includes(id)).map(({ query }) => query).join(' ')
    if (query) params.set('q', query)
    params.set('limit', String(targetPageSize))
    params.set('offset', String(targetPage * targetPageSize))
    try {
      const payload = await tendersApi.search<{ items: Tender[]; total: number }>(params)
      setResults(payload.items)
      setTotal(payload.total)
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t('tenders.search_error'))
      setResults([])
      setTotal(0)
    } finally {
      setLoading(false)
    }
  }

  async function exportSelectedTenders() {
    if (!selectedIds.size) return
    setExporting(true)
    try {
      await tendersApi.exportExcel(Array.from(selectedIds), currentLang)
      toast.success(t('tenders.export_success', { count: selectedIds.size }))
    } catch {
      toast.error(t('tenders.export_error'))
    } finally {
      setExporting(false)
    }
  }

  const allCurrentPageSelected = results.length > 0 && results.every((tender) => selectedIds.has(tender.tender_key ?? tender.source_id))

  function togglePageSelection(checked: boolean) {
    setSelectedIds((current) => {
      const next = new Set(current)
      for (const tender of results) {
        const id = tender.tender_key ?? tender.source_id
        if (checked) next.add(id)
        else next.delete(id)
      }
      return next
    })
  }

  async function saveSearch() {
    if (!saveName.trim()) return
    const filters: Record<string, string> = {}
    if (dateRange?.from) filters.published_from = format(dateRange.from, 'yyyy-MM-dd')
    if (dateRange?.to) filters.published_to = format(dateRange.to, 'yyyy-MM-dd')
    if (limit) filters.max_amount = limit
    const query = queryOverride || topics.filter(({ id }) => selectedTopics.includes(id)).map(({ query }) => query).join(' ')
    if (query) filters.q = query
    setSavingSearch(true)
    try {
      await savedSearchesApi.create({ name: saveName.trim(), filters, alerts_enabled: alertsEnabled })
      setSaveMessage(t('tenders.saved_success'))
      setSaveDialogOpen(false)
      setSaveName('')
    } catch {
      setSaveMessage(t('tenders.saved_action_error'))
    } finally {
      setSavingSearch(false)
    }
  }

  return (
    <main className="min-h-screen bg-[#f7f8fa] text-[#17211f]">
      <div className="mx-auto w-full max-w-[1600px] px-4 pb-20 sm:px-6 2xl:px-10">
        <section className="pb-8 pt-10">
          <div className="mb-3 flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.15em] text-[#698078]">
            <span className="size-2 rounded-full bg-[#36a27d]" /> {t('tenders.eyebrow')}
          </div>
          <div className="flex flex-col justify-between gap-5 md:flex-row md:items-end">
            <div>
              <h1 className="text-3xl font-semibold tracking-tight md:text-[38px]">{t('tenders.title')}</h1>
              <p className="mt-2 max-w-2xl text-[15px] leading-6 text-[#68736e]">
                {t('tenders.subtitle')}
              </p>
            </div>
            <a id="como-funciona" href="#como-funciona" className="flex items-center gap-2 text-sm font-medium text-[#315e50]">
              {t('tenders.how_analyze')} <ArrowUpRight size={16} />
            </a>
          </div>
        </section>

        <section id="busqueda" className="rounded-2xl border border-[#e5e9e6] bg-white p-5 shadow-[0_4px_20px_rgba(18,40,31,0.03)] md:p-6">
          <div className="mb-5 flex items-center justify-between">
             <div className="flex items-center gap-2 font-semibold"><SlidersHorizontal size={17} /> {t('tenders.criteria')}</div>
              <button onClick={() => { setDateRange(undefined); setLimit(''); setSelectedTopics([]); setQueryOverride('') }} className="text-sm text-[#708079] hover:text-[#183e35]">{t('tenders.clear_filters')}</button>
          </div>
          <div className="grid min-w-0 gap-5 sm:grid-cols-2 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(0,1.5fr)_auto] lg:items-end">
            <div className="text-sm font-medium">
              <span>{t('tenders.publication_range')}</span>
              <Popover open={calendarOpen} onOpenChange={setCalendarOpen}>
                <PopoverTrigger asChild>
                  <Button variant="outline" className="mt-2 h-11 w-full justify-start border-[#dfe5e1] bg-white px-3 text-left font-normal">
                    <CalendarDays className="mr-2 size-4 text-[#7c8983]" />
                    {dateRange?.from
                      ? dateRange.to
                        ? `${format(dateRange.from, 'd MMM yyyy', { locale: dateLocale })} – ${format(dateRange.to, 'd MMM yyyy', { locale: dateLocale })}`
                        : `${t('tenders.from')} ${format(dateRange.from, 'd MMM yyyy', { locale: dateLocale })}`
                      : t('tenders.any_date')}
                  </Button>
                </PopoverTrigger>
                <PopoverContent className="w-auto p-3" align="start">
                  <div className="mb-2 grid grid-cols-2 gap-1 sm:grid-cols-4">
                    {([
                      ['last7', t('tenders.preset_last7')],
                      ['thisWeek', t('tenders.preset_this_week')],
                      ['thisMonth', t('tenders.preset_this_month')],
                      ['thisYear', t('tenders.preset_this_year')],
                    ] as const).map(([preset, label]) => (
                      <Button key={preset} variant="ghost" size="sm" className="h-auto whitespace-normal px-2 py-2 text-xs" onClick={() => applyDatePreset(preset)}>
                        {label}
                      </Button>
                    ))}
                  </div>
                  <div className="border-t border-[#e5e9e6] pt-2">
                    <p className="mb-1 px-3 text-xs font-medium text-[#78847e]">{t('tenders.custom_range')}</p>
                    <Calendar
                      mode="range"
                      selected={dateRange}
                      onSelect={(selected) => {
                        setDateRange(selected)
                        if (selected?.from && selected.to) setCalendarOpen(false)
                      }}
                      locale={dateLocale}
                      numberOfMonths={2}
                      initialFocus
                    />
                  </div>
                </PopoverContent>
              </Popover>
            </div>
            <label className="block text-sm font-medium">
              {t('tenders.max_budget')}
              <span className="relative mt-2 block">
                <input type="number" value={limit} onChange={(event) => setLimit(event.target.value)} className="h-11 w-full rounded-lg border border-[#dfe5e1] bg-white px-3 pr-10 text-sm outline-none focus:border-[#608d7d]" />
                <span className="absolute right-3 top-1/2 -translate-y-1/2 text-sm text-[#7c8983]">€</span>
              </span>
            </label>
            <fieldset>
               <legend className="mb-2 text-sm font-medium">{t('tenders.interest_areas')}</legend>
              <div className="flex min-h-11 flex-wrap items-center gap-x-4 gap-y-2 rounded-lg border border-[#dfe5e1] px-3 py-2">
                <label className="flex cursor-pointer items-center gap-2 text-sm font-medium text-[#315e50]">
                  <input
                    type="checkbox"
                    checked={selectedTopics.length === 0 && !queryOverride}
                    onChange={() => { setSelectedTopics([]); setQueryOverride('') }}
                    className="accent-[#285b4a]"
                  />
                  {t('tenders.all_interest_areas')}
                </label>
                {topics.map((topic) => (
                  <label key={topic.id} className="flex cursor-pointer items-center gap-2 text-sm text-[#52615a]">
                    <input type="checkbox" checked={selectedTopics.includes(topic.id)} onChange={() => toggleTopic(topic.id)} className="accent-[#285b4a]" />
                    {t(topic.key)}
                  </label>
                ))}
              </div>
            </fieldset>
            <button onClick={() => void searchTenders()} disabled={loading} className="h-11 rounded-lg bg-[#183e35] px-5 text-sm font-semibold text-white transition hover:bg-[#245849] disabled:opacity-60">
              {loading ? t('tenders.searching') : t('tenders.search_button')}
            </button>
          </div>
          <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-xs text-[#78847e]"><CircleHelp size={14} /> {t('tenders.budget_hint')}</div>
            <div className="flex items-center gap-3">
              {saveMessage && <span role="status" className="text-xs text-[#315e50]">{saveMessage}</span>}
              <button onClick={() => { setSaveMessage(''); setSaveName(''); setAlertsEnabled(true); setSaveDialogOpen(true) }} className="flex items-center gap-2 rounded-lg border border-[#dfe5e1] px-3 py-2 text-sm font-medium text-[#315e50] hover:bg-[#f5f8f6]"><BookmarkPlus size={15} />{t('tenders.save_search')}</button>
            </div>
          </div>
        </section>
        <Dialog open={saveDialogOpen} onOpenChange={setSaveDialogOpen}>
          <DialogContent className="sm:max-w-md">
            <DialogHeader className="text-left">
              <DialogTitle>{t('tenders.save_search_dialog_title')}</DialogTitle>
              <DialogDescription>{t('tenders.save_search_dialog_description')}</DialogDescription>
            </DialogHeader>
            <form onSubmit={(event) => { event.preventDefault(); void saveSearch() }} className="space-y-5">
              <div className="space-y-2">
                <Label htmlFor="saved-search-name">{t('tenders.saved_search_name')}</Label>
                <Input
                  id="saved-search-name"
                  autoFocus
                  maxLength={100}
                  required
                  value={saveName}
                  onChange={(event) => setSaveName(event.target.value)}
                  placeholder={t('tenders.saved_name_prompt')}
                />
              </div>
              <div className="flex items-center justify-between gap-4 rounded-lg border p-3">
                <div className="space-y-1">
                  <Label htmlFor="saved-search-alerts">{t('tenders.saved_enable_alerts')}</Label>
                  <p className="text-sm text-muted-foreground">{t('tenders.saved_alerts_description')}</p>
                </div>
                <Switch id="saved-search-alerts" checked={alertsEnabled} onCheckedChange={setAlertsEnabled} />
              </div>
              <DialogFooter>
                <Button type="button" variant="outline" onClick={() => setSaveDialogOpen(false)} disabled={savingSearch}>{t('cancel')}</Button>
                <Button type="submit" disabled={savingSearch || !saveName.trim()}>
                  {savingSearch ? t('tenders.saving_search') : t('tenders.save_search')}
                </Button>
              </DialogFooter>
            </form>
          </DialogContent>
        </Dialog>
        <Dialog open={detailTender !== null} onOpenChange={(open) => { if (!open) setDetailTender(null) }}>
          <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-3xl">
            {detailTender && <>
              <DialogHeader className="text-left">
                <DialogTitle className="pr-6 text-xl leading-7">{detailTender.title || t('tenders.no_title')}</DialogTitle>
                <DialogDescription>{detailTender.contracting_authority || t('tenders.no_authority')} · {detailTender.expediente || t('tenders.no_reference')}</DialogDescription>
              </DialogHeader>
              <div className="grid gap-4 sm:grid-cols-2">
                {[
                  [t('tenders.amount_column'), detailTender.amount_without_vat_eur == null ? t('tenders.no_amount') : `${detailTender.amount_without_vat_eur.toLocaleString(currentLang === 'es' ? 'es-ES' : 'en-US')} €`],
                  [t('tenders.deadline'), detailTender.submission_deadline || t('tenders.check_notice')],
                  [t('tenders.duration'), detailTender.planned_duration || (detailTender.planned_start_date || detailTender.planned_end_date
                    ? `${detailTender.planned_start_date || '…'} – ${detailTender.planned_end_date || '…'}`
                    : t('tenders.detail_not_published'))],
                  [t('tenders.extensions'), detailTender.extension_details || t('tenders.detail_in_documents')],
                  [t('tenders.payment'), detailTender.payment_details || t('tenders.detail_in_documents')],
                  [t('tenders.submission'), detailTender.submission_details || t('tenders.detail_not_published')],
                ].map(([label, value]) => (
                  <div key={label} className="rounded-lg border bg-muted/20 p-3">
                    <div className="text-xs font-medium text-muted-foreground">{label}</div>
                    <div className="mt-1 text-sm font-medium">{value}</div>
                  </div>
                ))}
              </div>
              <section className="space-y-3">
                <div><h3 className="text-sm font-semibold">{t('tenders.awarding_criteria')}</h3><p className="text-xs text-muted-foreground">{t('tenders.awarding_hint')}</p></div>
                {detailTender.awarding_criteria?.length ? (
                  <div className="divide-y rounded-lg border">
                    {detailTender.awarding_criteria.map((criterion, index) => (
                      <div key={`${criterion.description}-${index}`} className="flex items-start justify-between gap-4 p-3">
                        <span className="text-sm">{criterion.description || t('tenders.detail_not_published')}</span>
                        {criterion.weight != null && <span className="shrink-0 rounded-md bg-muted px-2 py-1 text-xs font-semibold">{criterion.weight}%</span>}
                      </div>
                    ))}
                  </div>
                ) : <p className="rounded-lg border border-dashed p-4 text-sm text-muted-foreground">{t('tenders.detail_not_published')}</p>}
              </section>
              <section className="space-y-3">
                <h3 className="text-sm font-semibold">{t('tenders.tender_documents')}</h3>
                {detailTender.documents?.length ? (
                  <div className="grid gap-2 sm:grid-cols-2">
                    {detailTender.documents.map((document, index) => (
                      <a key={`${document.url}-${index}`} href={document.url} target="_blank" rel="noreferrer" className="flex min-w-0 items-center justify-between gap-3 rounded-lg border p-3 text-sm transition-colors hover:bg-muted/50">
                        <span className="min-w-0"><span className="block truncate font-medium">{document.name || document.document_type}</span><span className="text-xs text-muted-foreground">{document.document_type}</span></span>
                        <ExternalLink className="size-4 shrink-0 text-muted-foreground" />
                      </a>
                    ))}
                  </div>
                ) : <p className="rounded-lg border border-dashed p-4 text-sm text-muted-foreground">{t('tenders.detail_not_published')}</p>}
              </section>
              <div className="flex justify-end border-t pt-3">
                {detailTender.detail_url && <Button asChild variant="outline"><a href={detailTender.detail_url} target="_blank" rel="noreferrer">{t('tenders.official_notice')}<ArrowUpRight className="ml-2 size-4" /></a></Button>}
              </div>
            </>}
          </DialogContent>
        </Dialog>

        <section id="resultados" className="mt-9">
          <div className="mb-4 flex flex-wrap items-end justify-between gap-3">
            <div>
              <p className="text-xs font-semibold uppercase tracking-[0.13em] text-[#809089]">{t('tenders.results')}</p>
              <h2 className="mt-1 text-xl font-semibold">{searched ? t('tenders.tender_count', { count: total }) : t('tenders.recent')}</h2>
            </div>
            {searched && total > 0 && <p className="text-sm text-muted-foreground">{t('tenders.tender_count', { count: total })}</p>}
          </div>
          <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
            {[
            [t('tenders.publication'), dateRange?.from
              ? `${format(dateRange.from, 'd MMM yyyy', { locale: dateLocale })}${dateRange.to ? ` – ${format(dateRange.to, 'd MMM yyyy', { locale: dateLocale })}` : ' – …'}`
              : t('tenders.any_date')],
              [t('tenders.max_budget_label'), limit ? `${Number(limit).toLocaleString(currentLang === 'es' ? 'es-ES' : 'en-US')} €` : t('tenders.no_limit')],
              [t('tenders.selected_areas'), queryOverride || (selectedTopics.length
                ? t('tenders.area_count', { selected: selectedTopics.length, total: topics.length })
                : t('tenders.all_interest_areas'))],
              [t('tenders.scope'), t('tenders.all_spain')],
            ].map(([label, value]) => (
              <div key={label} className="rounded-xl border border-[#e7ebe8] bg-white px-4 py-3">
                <div className="text-xs text-[#829089]">{label}</div>
                <div className="mt-1 truncate text-sm font-medium">{value}</div>
              </div>
            ))}
          </div>
          {error ? (
            <div className="mt-4 rounded-xl border border-[#f1d8d5] bg-[#fff9f8] p-5 text-sm text-[#9d453b]">{error}</div>
          ) : results.length ? (
            <div className="mt-4 space-y-3">
              <BulkSelectionBar
                visible={selectedIds.size > 0}
                selectedCount={selectedIds.size}
                total={total}
                allPageSelected={allCurrentPageSelected}
                selectAllRecords={false}
                onSelectAllRecords={() => {}}
                onSelectPageOnly={() => {}}
                onClearSelection={() => setSelectedIds(new Set())}
                countLabel={t('tenders.selected_count', { count: selectedIds.size })}
                actions={
                  <DropdownMenuItem disabled={exporting} onClick={() => void exportSelectedTenders()}>
                    <Download className="mr-2 size-4" />
                    {exporting ? t('tenders.exporting') : t('tenders.export_excel')}
                  </DropdownMenuItem>
                }
              />
              <div className="min-w-0 rounded-md border bg-card">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead className="w-10">
                        <Checkbox
                          aria-label={t('tenders.select_page')}
                          checked={allCurrentPageSelected}
                          onCheckedChange={(checked) => togglePageSelection(checked === true)}
                        />
                      </TableHead>
                      <TableHead className="min-w-[20rem]">{t('tenders.result_tender')}</TableHead>
                      <TableHead className="min-w-[14rem]">{t('tenders.contracting_authority')}</TableHead>
                      <TableHead className="whitespace-nowrap">{t('tenders.amount_column')}</TableHead>
                      <TableHead className="whitespace-nowrap">{t('tenders.deadline')}</TableHead>
                      <TableHead className="w-14 text-right">{t('tenders.actions')}</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {results.map((tender) => (
                      <TableRow key={tender.tender_key ?? tender.source_id}>
                        <TableCell>
                          <Checkbox
                            aria-label={t('tenders.select_tender', { title: tender.title || t('tenders.no_title') })}
                            checked={selectedIds.has(tender.tender_key ?? tender.source_id)}
                            onCheckedChange={(checked) => setSelectedIds((current) => {
                              const next = new Set(current)
                              const id = tender.tender_key ?? tender.source_id
                              if (checked === true) next.add(id)
                              else next.delete(id)
                              return next
                            })}
                          />
                        </TableCell>
                        <TableCell className="max-w-[34rem]">
                          <p className="line-clamp-2 font-medium">{tender.title || t('tenders.no_title')}</p>
                          <p className="mt-1 text-xs text-muted-foreground">
                            {tender.expediente || t('tenders.no_reference')} · {tender.source === 'aggregated' ? t('tenders.aggregated') : tender.source === 'placsp' ? 'PLACSP' : tender.source_name || tender.source}
                          </p>
                        </TableCell>
                        <TableCell className="max-w-[20rem]">
                          <span className="line-clamp-2">{tender.contracting_authority || t('tenders.no_authority')}</span>
                        </TableCell>
                        <TableCell className="whitespace-nowrap">
                          {tender.amount_without_vat_eur != null
                            ? `${tender.amount_without_vat_eur.toLocaleString(currentLang === 'es' ? 'es-ES' : 'en-US')} €`
                            : t('tenders.no_amount')}
                        </TableCell>
                        <TableCell className="whitespace-nowrap text-muted-foreground">
                          {tender.submission_deadline || t('tenders.check_notice')}
                        </TableCell>
                        <TableCell className="text-right">
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <Button variant="ghost" size="icon" className="size-8" aria-label={t('tenders.row_actions', { title: tender.title || t('tenders.no_title') })}>
                                <MoreVertical className="size-4" />
                              </Button>
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end" className="w-52">
                              <DropdownMenuItem onSelect={() => setDetailTender(tender)}>
                                <FileSearch className="mr-2 size-4" />{t('tenders.view_details')}
                              </DropdownMenuItem>
                              {tender.detail_url && (
                                <DropdownMenuItem asChild>
                                  <a href={tender.detail_url} target="_blank" rel="noreferrer">
                                    <ArrowUpRight className="mr-2 size-4" />{t('tenders.official_notice')}
                                  </a>
                                </DropdownMenuItem>
                              )}
                            </DropdownMenuContent>
                          </DropdownMenu>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
              <DataTablePagination
                currentPage={pageIndex + 1}
                lastPage={Math.max(1, Math.ceil(total / pageSize))}
                perPage={pageSize}
                total={total}
                selectedCount={0}
                onPageChange={(page) => void searchTenders(page - 1)}
                onPerPageChange={(value) => {
                  const nextPageSize = Number(value)
                  setPageSize(nextPageSize)
                  void searchTenders(0, nextPageSize)
                }}
              />
            </div>
          ) : (
            <div className="mt-4 flex min-h-64 flex-col items-center justify-center rounded-2xl border border-dashed border-[#d6dfd9] bg-white px-6 py-10 text-center">
              <span className="grid size-12 place-items-center rounded-2xl bg-[#edf4f0] text-[#346554]"><FileSearch size={22} /></span>
              <h3 className="mt-4 font-semibold">{searched ? t('tenders.no_matches') : t('tenders.empty_title')}</h3>
              <p className="mt-2 max-w-lg text-sm leading-6 text-[#77837d]">
                {searched ? t('tenders.no_matches_help') : t('tenders.empty_help')}
              </p>
            </div>
          )}
        </section>
        <footer className="mt-8 flex flex-col justify-between gap-2 border-t border-[#e6eae7] pt-5 text-xs text-[#87928c] sm:flex-row">
          <span>{t('tenders.footer_disclaimer')}</span>
          <span>{t('tenders.footer_location')}</span>
        </footer>
      </div>
    </main>
  )
}
