import { useEffect, useState } from 'react'
import { Bell, CheckCircle, ExternalLink, LoaderCircle, Trash2, X } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'
import { notificationHeading, notificationMessage } from '@/lib/notification-format'
import { useI18n } from '@/i18n/context'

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

export default function NotificationCardList() {
  const { t, currentLang } = useI18n()
  const [items, setItems] = useState<Notification[]>([])
  const [loading, setLoading] = useState(true)
  const [busyId, setBusyId] = useState<string | null>(null)

  useEffect(() => {
    let active = true
    axios.get(endpoints.notifications.list)
      .then((response) => {
        if (active) setItems((response.data.notifications as Notification[]).slice(0, 5))
      })
      .catch((error) => console.error(t('error_fetching_notifications'), error))
      .finally(() => { if (active) setLoading(false) })
    return () => { active = false }
  }, [t])

  async function markRead(id: string) {
    setBusyId(id)
    try {
      await axios.put(endpoints.notifications.markRead(id))
      setItems((current) => current.map((item) => item.id === id ? { ...item, read_at: new Date().toISOString() } : item))
    } catch (error) {
      console.error(t('error_marking_notification_as_read'), error)
    } finally {
      setBusyId(null)
    }
  }

  async function markAllRead() {
    setBusyId('all')
    try {
      await axios.put(endpoints.notifications.markAllRead)
      const now = new Date().toISOString()
      setItems((current) => current.map((item) => ({ ...item, read_at: item.read_at ?? now })))
    } catch (error) {
      console.error(t('error_marking_all_notifications_as_read'), error)
    } finally {
      setBusyId(null)
    }
  }

  async function deleteOne(id: string) {
    setBusyId(id)
    try {
      await axios.delete(endpoints.notifications.detail(id))
      setItems((current) => current.filter((item) => item.id !== id))
    } catch (error) {
      console.error(t('error_deleting_notification'), error)
    } finally {
      setBusyId(null)
    }
  }

  async function deleteAll() {
    setBusyId('all')
    try {
      await axios.delete(endpoints.notifications.list)
      setItems([])
    } catch (error) {
      console.error(t('error_deleting_all_notifications'), error)
    } finally {
      setBusyId(null)
    }
  }

  if (loading) return <div className="flex h-28 items-center justify-center text-muted-foreground"><LoaderCircle className="size-5 animate-spin" /></div>
  if (!items.length) return (
    <div className="flex flex-col items-center justify-center px-4 py-10 text-center text-muted-foreground">
      <Bell className="mb-2 size-6" />
      <p className="text-sm">{t('no_notifications_yet')}</p>
    </div>
  )

  const locale = currentLang === 'es' ? 'es-ES' : 'en-US'
  const typeClasses: Record<string, string> = {
    success: 'border-green-200 bg-green-50 text-green-700 dark:border-green-900 dark:bg-green-950 dark:text-green-300',
    warning: 'border-yellow-200 bg-yellow-50 text-yellow-700 dark:border-yellow-900 dark:bg-yellow-950 dark:text-yellow-300',
    error: 'border-red-200 bg-red-50 text-red-700 dark:border-red-900 dark:bg-red-950 dark:text-red-300',
    info: 'border-blue-200 bg-blue-50 text-blue-700 dark:border-blue-900 dark:bg-blue-950 dark:text-blue-300',
  }
  const typeLabels: Record<string, string> = {
    success: t('tenders.alert_type_success'),
    warning: t('tenders.alert_type_warning'),
    error: t('tenders.alert_type_error'),
    info: t('tenders.alert_type_info'),
  }
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" disabled={items.every((item) => item.read_at !== null) || busyId !== null} onClick={() => void markAllRead()}>
          <CheckCircle className="mr-2 size-4" />{t('mark_all_read')}
        </Button>
        <Button variant="outline" size="sm" disabled={busyId !== null} onClick={() => void deleteAll()}>
          <Trash2 className="mr-2 size-4" />{t('delete_all')}
        </Button>
      </div>
      {items.map((item) => (
        <Card key={item.id} className={!item.read_at ? 'border-l-4 border-l-primary' : ''}>
          <CardHeader className="pb-2">
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <CardTitle className="text-sm leading-5">{notificationHeading(item, t)}</CardTitle>
                {item.notification_data?.kind === 'tender_match' && (
                  <p className="mt-1 text-xs text-muted-foreground">{t('tenders.notification_official_tender')}: {item.title}</p>
                )}
              </div>
              <div className="flex shrink-0 items-center gap-1">
                <Badge variant="outline" className={`text-[10px] ${typeClasses[item.type_color] ?? typeClasses.info}`}>
                  {typeLabels[item.type_color] ?? item.type_color}
                </Badge>
                {!item.read_at && (
                  <Button variant="ghost" size="icon" className="size-7" title={t('mark_as_read')} aria-label={t('mark_as_read')} disabled={busyId !== null} onClick={() => void markRead(item.id)}>
                    <CheckCircle className="size-4" />
                  </Button>
                )}
                <Button variant="ghost" size="icon" className="size-7 text-muted-foreground hover:text-destructive" title={t('delete')} aria-label={t('delete')} disabled={busyId !== null} onClick={() => void deleteOne(item.id)}>
                  <X className="size-4" />
                </Button>
              </div>
            </div>
            <time dateTime={item.created_at} className="text-xs text-muted-foreground">
              {new Date(item.created_at).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })}
            </time>
          </CardHeader>
          <CardContent className="pt-0">
            <p className="text-sm leading-5">{notificationMessage(item, t)}</p>
            {item.detail_url && (
              <Button asChild variant="link" size="sm" className="mt-2 h-auto px-0">
                <a href={item.detail_url} target="_blank" rel="noreferrer">{t('tenders.official_notice')}<ExternalLink className="ml-1 size-3" /></a>
              </Button>
            )}
          </CardContent>
        </Card>
      ))}
    </div>
  )
}
