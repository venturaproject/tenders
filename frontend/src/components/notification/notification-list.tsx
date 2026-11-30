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
import { Bell, Check, ExternalLink, LoaderCircle, Search, Trash2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { DataTableColumnHeader } from '@/components/data-table/data-table-column-header'
import { DataTablePagination } from '@/components/data-table/data-table-pagination'
import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'
import { useI18n } from '@/i18n/context'
import { notificationHeading, notificationMessage } from '@/lib/notification-format'

interface Notification {
  id: string
  title: string
  message: string
  detail_url?: string | null
  created_at: string
  read_at: string | null
  type_color: string
  notification_data?: Record<string, unknown> | null
}

const NotificationList = () => {
  const [notifications, setNotifications] = useState<Notification[]>([])
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState<string | null>(null)
  const [search, setSearch] = useState('')
  const [sorting, setSorting] = useState<SortingState>([{ id: 'created_at', desc: true }])
  const { t, currentLang } = useI18n()
  const locale = currentLang === 'es' ? 'es-ES' : 'en-US'

  const fetchNotifications = useCallback(async () => {
    try {
      const response = await axios.get(endpoints.notifications.list)
      setNotifications(response.data.notifications)
    } catch (error) {
      console.error(t('error_fetching_notifications'), error)
      setNotifications([])
    } finally {
      setLoading(false)
    }
  }, [t])
  useEffect(() => { void fetchNotifications() }, [fetchNotifications])

  async function markRead(id: string) {
    setBusy(id)
    try {
      await axios.put(endpoints.notifications.markRead(id))
      setNotifications((items) => items.map((item) => item.id === id ? { ...item, read_at: new Date().toISOString() } : item))
    } catch (error) {
      console.error(t('error_marking_notification_as_read'), error)
    } finally { setBusy(null) }
  }

  async function markAllRead() {
    setBusy('all')
    try {
      await axios.put(endpoints.notifications.markAllRead)
      const now = new Date().toISOString()
      setNotifications((items) => items.map((item) => ({ ...item, read_at: item.read_at ?? now })))
    } catch (error) {
      console.error(t('error_marking_all_notifications_as_read'), error)
    } finally { setBusy(null) }
  }

  async function deleteOne(id: string) {
    setBusy(id)
    try {
      await axios.delete(endpoints.notifications.detail(id))
      setNotifications((items) => items.filter((item) => item.id !== id))
    } catch (error) {
      console.error(t('error_deleting_notification'), error)
    } finally { setBusy(null) }
  }

  async function deleteAll() {
    setBusy('all')
    try {
      await axios.delete(endpoints.notifications.list)
      setNotifications([])
    } catch (error) {
      console.error(t('error_deleting_all_notifications'), error)
    } finally { setBusy(null) }
  }

  const unread = notifications.filter((item) => !item.read_at).length
  const columns = useMemo<ColumnDef<Notification>[]>(() => [
    {
      accessorKey: 'title',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.alert_table_alert')} />,
      cell: ({ row }) => (
        <div className="min-w-56 max-w-2xl">
          <div className="flex items-center gap-2">
            <span className="font-medium">{notificationHeading(row.original, t)}</span>
            {!row.original.read_at && <Badge variant="secondary" className="h-5 px-1.5 text-[10px]">{t('tenders.alert_new')}</Badge>}
          </div>
          {row.original.notification_data?.kind === 'tender_match' && (
            <p className="mt-1 line-clamp-1 text-xs text-muted-foreground">{t('tenders.notification_official_tender')}: {row.original.title}</p>
          )}
          <p className="mt-1 line-clamp-2 text-sm text-muted-foreground">{notificationMessage(row.original, t)}</p>
        </div>
      ),
    },
    {
      id: 'status',
      accessorFn: (row) => row.read_at ? t('tenders.alert_status_read') : t('tenders.alert_status_unread'),
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.alert_table_status')} />,
      cell: ({ row }) => (
        <Badge variant={row.original.read_at ? 'outline' : 'secondary'}>
          {row.original.read_at ? t('tenders.alert_status_read') : t('tenders.alert_status_unread')}
        </Badge>
      ),
    },
    {
      id: 'created_at',
      accessorFn: (row) => new Date(row.created_at),
      sortingFn: 'datetime',
      header: ({ column }) => <DataTableColumnHeader column={column} title={t('tenders.alert_table_date')} />,
      cell: ({ row }) => (
        <time className="whitespace-nowrap text-sm text-muted-foreground" dateTime={row.original.created_at}>
          {new Date(row.original.created_at).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })}
        </time>
      ),
    },
    {
      id: 'actions',
      enableSorting: false,
      enableHiding: false,
      header: () => <div className="text-right">{t('actions')}</div>,
      cell: ({ row }) => {
        const item = row.original
        const isBusy = busy !== null
        return (
          <div className="flex justify-end gap-1">
            {item.detail_url && (
              <Button asChild variant="ghost" size="icon" className="size-8" title={t('tenders.official_notice')} aria-label={t('tenders.official_notice')}>
                <a href={item.detail_url} target="_blank" rel="noreferrer"><ExternalLink className="size-4" /></a>
              </Button>
            )}
            {!item.read_at && (
              <Button variant="ghost" size="icon" className="size-8" title={t('mark_as_read')} aria-label={t('mark_as_read')} disabled={isBusy} onClick={() => void markRead(item.id)}>
                <Check className="size-4" />
              </Button>
            )}
            <Button variant="ghost" size="icon" className="size-8 text-muted-foreground hover:text-destructive" title={t('delete')} aria-label={t('delete')} disabled={isBusy} onClick={() => void deleteOne(item.id)}>
              <Trash2 className="size-4" />
            </Button>
          </div>
        )
      },
    },
  ], [busy, locale, t])

  const table = useReactTable({
    data: notifications,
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
    <Card className="overflow-hidden">
      <CardHeader className="flex flex-col justify-between gap-4 space-y-0 sm:flex-row sm:items-center">
        <div className="space-y-1">
          <CardTitle className="text-base">{t('tenders.alerts_center')}</CardTitle>
          <CardDescription>
            {unread > 0 ? t('tenders.alerts_unread_count', { count: unread }) : t('tenders.alerts_description')}
          </CardDescription>
        </div>
        {notifications.length > 0 && (
          <div className="flex w-full flex-col gap-2 sm:w-auto sm:flex-row sm:items-center">
            <div className="relative w-full sm:w-64">
              <Search className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
              <Input value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t('tenders.alert_table_filter')} className="pl-9" />
            </div>
            <div className="flex shrink-0 items-center gap-2">
              <Button variant="outline" size="sm" onClick={() => void markAllRead()} disabled={unread === 0 || busy !== null}>
                <Check className="mr-2 size-4" />{t('mark_all_read')}
              </Button>
              <Button variant="ghost" size="sm" onClick={() => void deleteAll()} disabled={busy !== null}>
                <Trash2 className="mr-2 size-4" />{t('delete_all')}
              </Button>
            </div>
          </div>
        )}
      </CardHeader>
      <CardContent className="space-y-4">
        {loading ? (
          <div className="flex h-36 items-center justify-center text-muted-foreground"><LoaderCircle className="size-5 animate-spin" /></div>
        ) : notifications.length ? (
          <>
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
          </>
        ) : (
          <div className="flex min-h-56 flex-col items-center justify-center px-6 py-10 text-center">
            <div className="mb-3 flex size-11 items-center justify-center rounded-full bg-muted text-muted-foreground"><Bell className="size-5" /></div>
            <p className="text-sm font-medium">{t('no_notifications_yet')}</p>
            <p className="mt-1 max-w-sm text-sm text-muted-foreground">{t('tenders.alerts_description')}</p>
          </div>
        )}
      </CardContent>
    </Card>
  )
}

export default NotificationList
