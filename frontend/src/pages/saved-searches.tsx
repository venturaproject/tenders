import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
} from '@tanstack/react-table'
import { ArrowUpRight, Bell, BellOff, Play, Search, Trash2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { DataTableColumnHeader } from '@/components/data-table/data-table-column-header'
import { useI18n } from '@/i18n/context'
import { savedSearchesApi, type SavedTenderSearch } from '@/services/saved-searches-api'
import { DataTablePagination } from '@/components/data-table/data-table-pagination'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'

function normalizedFilters(
  filters: Record<string, string>,
  t: (key: string) => string,
  locale: string,
) {
  const normalized: { key: string; label: string; value: string }[] = []
  const from = filters.published_from
  const to = filters.published_to
  if (from || to) {
    const date = (value: string) => new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(new Date(`${value}T12:00:00`))
    const range = from && to
      ? `${date(from)} – ${date(to)}`
      : from
        ? `${t('tenders.saved_filter_from')} ${date(from)}`
        : `${t('tenders.saved_filter_until')} ${date(to!)}`
    normalized.push({ key: 'publication', label: t('tenders.publication'), value: range })
  }
  if (filters.max_amount) {
    const value = Number(filters.max_amount)
    normalized.push({
      key: 'budget',
      label: t('tenders.max_budget_label'),
      value: Number.isFinite(value)
        ? new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR', maximumFractionDigits: 0 }).format(value)
        : filters.max_amount,
    })
  }
  if (filters.q) {
    const topics: [string, string][] = [
      ['Desarrollo web', 'tenders.topic_web'],
      ['Software', 'tenders.topic_software'],
      ['Inteligencia artificial', 'tenders.topic_ai'],
    ]
    let remaining = filters.q
    const selected = topics.flatMap(([phrase, key]) => {
      const found = remaining.toLocaleLowerCase().includes(phrase.toLocaleLowerCase())
      if (found) remaining = remaining.replace(new RegExp(phrase, 'ig'), ' ')
      return found ? [t(key)] : []
    })
    const extra = remaining.trim().replace(/\s+/g, ' ')
    if (extra) selected.push(extra)
    normalized.push({
      key: 'topics',
      label: t('tenders.interest_areas'),
      value: selected.join(', ') || filters.q,
    })
  }
  return normalized
}

export default function SavedSearchesPage() {
  const { t, currentLang } = useI18n()
  const [items, setItems] = useState<SavedTenderSearch[]>([])
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')
  const [filter, setFilter] = useState('')
  const [sorting, setSorting] = useState<SortingState>([{ id: 'updated_at', desc: true }])
  const [busyId, setBusyId] = useState<string | null>(null)
  const locale = currentLang === 'es' ? 'es-ES' : 'en-US'

  const refresh = useCallback(async () => {
    setLoading(true)
    try {
      setItems(await savedSearchesApi.list())
      setError('')
    } catch {
      setError(t('tenders.saved_load_error'))
    } finally {
      setLoading(false)
    }
  }, [t])
  useEffect(() => { void refresh() }, [refresh])

  async function remove(item: SavedTenderSearch) {
    setBusyId(item.id)
    try {
      await savedSearchesApi.remove(item.id)
      setItems((current) => current.filter((saved) => saved.id !== item.id))
    } catch {
      setError(t('tenders.saved_action_error'))
    } finally {
      setBusyId(null)
    }
  }

  async function toggleAlerts(item: SavedTenderSearch) {
    setBusyId(item.id)
    try {
      const updated = await savedSearchesApi.update(item.id, {
        name: item.name,
        filters: item.filters,
        alerts_enabled: !item.alerts_enabled,
      })
      setItems((current) => current.map((search) => search.id === item.id ? updated : search))
    } catch {
      setError(t('tenders.saved_action_error'))
    } finally {
      setBusyId(null)
    }
  }

  function run(item: SavedTenderSearch) {
    const params = new URLSearchParams(item.filters)
    window.location.assign(`/admin/tenders?${params.toString()}`)
  }

  const columns = useMemo<ColumnDef<SavedTenderSearch>[]>(() => [
    {
      accessorKey: 'name',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.saved_table_name')} />,
      cell: ({ row }) => <span className="font-medium">{row.original.name}</span>,
    },
    {
      id: 'filters',
      accessorFn: (row) => normalizedFilters(row.filters, t, locale).map((filter) => `${filter.label} ${filter.value}`).join(' '),
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.saved_table_filters')} />,
      cell: ({ row }) => (
        <div className="flex max-w-[38rem] flex-wrap gap-1.5">
          {normalizedFilters(row.original.filters, t, locale).length ? normalizedFilters(row.original.filters, t, locale).map((filter) => (
            <span key={filter.key} className="inline-flex max-w-full items-center gap-1.5 rounded-md border bg-muted/30 px-2 py-1 text-xs">
              <span className="shrink-0 text-muted-foreground">{filter.label}</span>
              <span className="truncate font-medium">{filter.value}</span>
            </span>
          )) : <span className="text-sm text-muted-foreground">{t('tenders.saved_any_filter')}</span>}
        </div>
      ),
    },
    {
      id: 'alerts_enabled',
      accessorFn: (row) => row.alerts_enabled ? t('tenders.saved_alerts_on') : t('tenders.saved_alerts_off'),
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.saved_table_alerts')} />,
      cell: ({ row }) => (
        <span className="inline-flex items-center gap-2 whitespace-nowrap">
          {row.original.alerts_enabled
            ? <Bell className="size-4 text-primary" />
            : <BellOff className="size-4 text-muted-foreground" />}
          {row.original.alerts_enabled ? t('tenders.saved_alerts_on') : t('tenders.saved_alerts_off')}
        </span>
      ),
    },
    {
      id: 'updated_at',
      sortingFn: 'datetime',
      accessorFn: (row) => new Date(row.updated_at),
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.saved_table_updated')} />,
      cell: ({ row }) => (
        <span className="whitespace-nowrap text-muted-foreground">
          {new Date(row.original.updated_at).toLocaleDateString(locale, { dateStyle: 'medium' })}
        </span>
      ),
    },
    {
      id: 'actions',
      enableSorting: false,
      enableHiding: false,
      header: () => <div className="text-right">{t('actions')}</div>,
      cell: ({ row }) => {
        const item = row.original
        const isBusy = busyId === item.id
        return (
          <div className="flex justify-end gap-1">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button variant="ghost" size="icon" className="size-8" aria-label={t('tenders.saved_run')} onClick={() => run(item)}>
                  <Play className="size-4" />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{t('tenders.saved_run')}</TooltipContent>
            </Tooltip>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8"
                  aria-label={item.alerts_enabled ? t('tenders.saved_disable_alerts') : t('tenders.saved_enable_alerts')}
                  disabled={busyId !== null}
                  onClick={() => void toggleAlerts(item)}
                >
                  {item.alerts_enabled ? <BellOff className="size-4" /> : <Bell className="size-4" />}
                </Button>
              </TooltipTrigger>
              <TooltipContent>{item.alerts_enabled ? t('tenders.saved_disable_alerts') : t('tenders.saved_enable_alerts')}</TooltipContent>
            </Tooltip>
            <Tooltip>
              <TooltipTrigger asChild>
                <Button variant="ghost" size="icon" className="size-8 text-muted-foreground hover:text-destructive" aria-label={t('delete')} disabled={isBusy || busyId !== null} onClick={() => void remove(item)}>
                  <Trash2 className="size-4" />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{t('delete')}</TooltipContent>
            </Tooltip>
          </div>
        )
      },
    },
  ], [busyId, locale, t])

  const table = useReactTable({
    data: items,
    columns,
    state: { sorting, globalFilter: filter },
    onSortingChange: setSorting,
    onGlobalFilterChange: setFilter,
    globalFilterFn: 'includesString',
    getCoreRowModel: getCoreRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    initialState: { pagination: { pageSize: 10 } },
  })

  return (
    <main className="min-h-screen bg-[#f7f8fa] px-6 pb-16 pt-10 text-[#17211f]">
      <div className="mx-auto max-w-7xl">
        <header className="mb-7">
          <p className="text-xs font-semibold uppercase tracking-[0.15em] text-[#698078]">{t('tenders.workspace')}</p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight">{t('tenders.nav_saved')}</h1>
          <p className="mt-2 text-sm text-[#68736e]">{t('tenders.saved_description')}</p>
        </header>
        {error && <div role="alert" className="mb-4 rounded-lg border border-destructive/30 bg-destructive/5 p-3 text-sm text-destructive">{error}</div>}
        {loading ? (
          <div className="rounded-md border bg-card py-12 text-center text-sm text-muted-foreground">{t('loading')}</div>
        ) : items.length ? (
          <section className="space-y-4 rounded-md border bg-card p-4">
            <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
              <h2 className="text-lg font-semibold">{t('tenders.saved_table_heading')}</h2>
              <div className="relative w-full sm:max-w-xs">
                <Search className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
                <Input value={filter} onChange={(event) => setFilter(event.target.value)} placeholder={t('tenders.saved_table_filter_placeholder')} className="pl-9" />
              </div>
            </div>
            <div className="rounded-md border">
              <Table>
                <TableHeader>
                  {table.getHeaderGroups().map((group) => (
                    <TableRow key={group.id}>
                      {group.headers.map((header) => (
                        <TableHead key={header.id} className={header.column.id === 'actions' ? 'text-right' : undefined}>
                          {header.isPlaceholder ? null : flexRender(header.column.columnDef.header, header.getContext())}
                        </TableHead>
                      ))}
                    </TableRow>
                  ))}
                </TableHeader>
                <TableBody>
                  {table.getRowModel().rows.length ? table.getRowModel().rows.map((row) => (
                    <TableRow key={row.id}>
                      {row.getVisibleCells().map((cell) => (
                        <TableCell key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</TableCell>
                      ))}
                    </TableRow>
                  )) : (
                    <TableRow><TableCell colSpan={columns.length} className="h-24 text-center text-muted-foreground">{t('no_results')}</TableCell></TableRow>
                  )}
                </TableBody>
              </Table>
            </div>
            <DataTablePagination
              currentPage={table.getState().pagination.pageIndex + 1}
              lastPage={Math.max(1, table.getPageCount())}
              perPage={table.getState().pagination.pageSize}
              total={table.getFilteredRowModel().rows.length}
              selectedCount={0}
              onPageChange={(page) => table.setPageIndex(page - 1)}
              onPerPageChange={(value) => table.setPageSize(Number(value))}
            />
          </section>
        ) : (
          <div className="rounded-xl border border-dashed border-[#d6dfd9] bg-white px-6 py-14 text-center">
            <h2 className="font-semibold">{t('tenders.saved_empty_title')}</h2>
            <p className="mx-auto mt-2 max-w-lg text-sm text-[#77837d]">{t('tenders.saved_empty_description')}</p>
            <Button asChild className="mt-5"><a href="/admin/tenders">{t('tenders.search_button')} <ArrowUpRight className="ml-2 size-4" /></a></Button>
          </div>
        )}
      </div>
    </main>
  )
}
