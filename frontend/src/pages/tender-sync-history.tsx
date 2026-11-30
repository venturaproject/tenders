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
import { CheckCircle2, CircleAlert, LoaderCircle, RefreshCw, Search } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { DataTableColumnHeader } from '@/components/data-table/data-table-column-header'
import { DataTablePagination } from '@/components/data-table/data-table-pagination'
import { useI18n } from '@/i18n/context'
import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'

interface SyncRun {
  id: number
  started_at: string
  finished_at: string | null
  status: 'running' | 'success' | 'failed'
  tenders_processed: number
  error: string | null
}

export default function TenderSyncHistoryPage() {
  const { t, currentLang } = useI18n()
  const [items, setItems] = useState<SyncRun[]>([])
  const [loading, setLoading] = useState(true)
  const [search, setSearch] = useState('')
  const [selectedRun, setSelectedRun] = useState<SyncRun | null>(null)
  const [sorting, setSorting] = useState<SortingState>([{ id: 'started_at', desc: true }])
  const locale = currentLang === 'es' ? 'es-ES' : 'en-US'
  const formatDateTime = (value: string) => new Intl.DateTimeFormat(locale, {
    dateStyle: 'full',
    timeStyle: 'long',
  }).format(new Date(value))

  const refresh = useCallback(async () => {
    setLoading(true)
    try {
      const response = await axios.get(endpoints.tenderSync)
      setItems(response.data.items)
    } catch (error) {
      console.error('Failed to fetch tender synchronization history', error)
    } finally {
      setLoading(false)
    }
  }, [])
  useEffect(() => { void refresh() }, [refresh])
  useEffect(() => {
    if (!items.some((item) => item.status === 'running')) return
    const interval = window.setInterval(() => void refresh(), 10_000)
    return () => window.clearInterval(interval)
  }, [items, refresh])

  const columns = useMemo<ColumnDef<SyncRun>[]>(() => [
    {
      id: 'sources',
      header: () => t('tenders.sync_source'),
      cell: () => (
        <div className="flex flex-col items-start gap-1">
          <Badge variant="outline">{t('tenders.sync_source_placsp')}</Badge>
          <Badge variant="outline">{t('tenders.sync_source_aggregated')}</Badge>
        </div>
      ),
    },
    {
      id: 'started_at',
      accessorFn: (row) => new Date(row.started_at),
      sortingFn: 'datetime',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.sync_started')} />,
      cell: ({ row }) => new Date(row.original.started_at).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' }),
    },
    {
      accessorKey: 'status',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.sync_status')} />,
      cell: ({ row }) => {
        const status = row.original.status
        return (
          <div className="flex items-center gap-1">
            <Badge variant={status === 'success' ? 'secondary' : status === 'failed' ? 'destructive' : 'outline'} className="gap-1">
              {status === 'success' ? <CheckCircle2 className="size-3" /> : status === 'failed' ? <CircleAlert className="size-3" /> : <LoaderCircle className="size-3 animate-spin" />}
              {t(`tenders.sync_${status}`)}
            </Badge>
            {status === 'failed' && (
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-8 text-destructive hover:text-destructive"
                    onClick={() => setSelectedRun(row.original)}
                    aria-label={t('tenders.sync_view_details')}
                  >
                    <CircleAlert className="size-4" />
                  </Button>
                </TooltipTrigger>
                <TooltipContent>{t('tenders.sync_view_details')}</TooltipContent>
              </Tooltip>
            )}
          </div>
        )
      },
    },
    {
      accessorKey: 'tenders_processed',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.sync_processed')} />,
      cell: ({ row }) => row.original.tenders_processed.toLocaleString(locale),
    },
    {
      id: 'duration',
      accessorFn: (row) => row.finished_at ? new Date(row.finished_at).getTime() - new Date(row.started_at).getTime() : null,
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.sync_duration')} />,
      cell: ({ row }) => {
        const run = row.original
        if (!run.finished_at) return t('tenders.sync_in_progress')
        const seconds = Math.max(0, Math.round((new Date(run.finished_at).getTime() - new Date(run.started_at).getTime()) / 1000))
        return seconds < 60 ? t('tenders.sync_seconds', { count: seconds }) : t('tenders.sync_minutes', { count: Math.floor(seconds / 60), seconds: seconds % 60 })
      },
    },
  ], [locale, t])

  const table = useReactTable({
    data: items,
    columns,
    state: { sorting, globalFilter: search },
    onSortingChange: setSorting,
    onGlobalFilterChange: setSearch,
    globalFilterFn: 'includesString',
    getCoreRowModel: getCoreRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    initialState: { pagination: { pageSize: 10 } },
  })

  return (
    <div className="mx-auto w-full max-w-7xl space-y-5 px-6">
      <Card>
        <CardHeader className="flex flex-col justify-between gap-4 space-y-0 sm:flex-row sm:items-center">
          <div>
            <CardTitle className="text-base">{t('tenders.sync_history')}</CardTitle>
            <p className="mt-1 text-sm text-muted-foreground">{t('tenders.sync_history_description')}</p>
          </div>
          <div className="flex w-full flex-col gap-2 sm:w-auto sm:flex-row sm:items-center">
            <div className="relative w-full sm:w-64">
              <Search className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
              <Input value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t('tenders.sync_filter')} className="pl-9" />
            </div>
            <Button variant="outline" size="sm" onClick={() => void refresh()} disabled={loading}>
              <RefreshCw className={`mr-2 size-4 ${loading ? 'animate-spin' : ''}`} />{t('refresh')}
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {loading && !items.length ? (
            <div className="flex h-36 items-center justify-center text-muted-foreground"><LoaderCircle className="size-5 animate-spin" /></div>
          ) : (
            <>
              <div className="rounded-md border">
                <Table>
                  <TableHeader>
                    {table.getHeaderGroups().map((group) => (
                      <TableRow key={group.id}>
                        {group.headers.map((header) => (
                          <TableHead key={header.id}>{header.isPlaceholder ? null : flexRender(header.column.columnDef.header, header.getContext())}</TableHead>
                        ))}
                      </TableRow>
                    ))}
                  </TableHeader>
                  <TableBody>
                    {table.getRowModel().rows.length ? table.getRowModel().rows.map((row) => (
                      <TableRow key={row.id}>
                        {row.getVisibleCells().map((cell) => <TableCell key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</TableCell>)}
                      </TableRow>
                    )) : <TableRow><TableCell colSpan={columns.length} className="h-24 text-center text-muted-foreground">{t('no_results')}</TableCell></TableRow>}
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
            </>
          )}
        </CardContent>
      </Card>
      <Dialog open={selectedRun !== null} onOpenChange={(open) => { if (!open) setSelectedRun(null) }}>
        <DialogContent className="max-h-[85vh] overflow-y-auto sm:max-w-xl">
          {selectedRun && (
            <>
              <DialogHeader className="text-left">
                <DialogTitle className="flex items-center gap-2">
                  <CircleAlert className="size-5 text-destructive" />
                  {t('tenders.sync_failure_details')}
                </DialogTitle>
                <DialogDescription>{t('tenders.sync_failure_description')}</DialogDescription>
              </DialogHeader>
              <dl className="grid gap-4 rounded-lg border bg-muted/30 p-4 sm:grid-cols-2">
                <div className="space-y-1">
                  <dt className="text-sm text-muted-foreground">{t('tenders.sync_started')}</dt>
                  <dd className="font-medium">{formatDateTime(selectedRun.started_at)}</dd>
                </div>
                <div className="space-y-1">
                  <dt className="text-sm text-muted-foreground">{t('tenders.sync_finished')}</dt>
                  <dd className="font-medium">
                    {selectedRun.finished_at ? formatDateTime(selectedRun.finished_at) : t('tenders.sync_in_progress')}
                  </dd>
                </div>
                <div className="space-y-1">
                  <dt className="text-sm text-muted-foreground">{t('tenders.sync_status')}</dt>
                  <dd>
                    <Badge variant="destructive" className="gap-1">
                      <CircleAlert className="size-3" />{t(`tenders.sync_${selectedRun.status}`)}
                    </Badge>
                  </dd>
                </div>
                <div className="space-y-1">
                  <dt className="text-sm text-muted-foreground">{t('tenders.sync_processed')}</dt>
                  <dd className="font-medium">{selectedRun.tenders_processed.toLocaleString(locale)}</dd>
                </div>
              </dl>
              <section className="space-y-2">
                <h3 className="text-sm font-medium">{t('tenders.sync_error')}</h3>
                <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-md border bg-muted p-3 font-mono text-sm text-destructive">
                  {selectedRun.error}
                </pre>
              </section>
              <p className="rounded-md border border-border bg-muted/30 p-3 text-sm text-muted-foreground">
                {t('tenders.sync_failure_help')}
              </p>
            </>
          )}
        </DialogContent>
      </Dialog>
    </div>
  )
}
