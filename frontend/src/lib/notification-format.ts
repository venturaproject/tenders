type Translate = (key: string, params?: Record<string, string | number>) => string

export interface LocalizableNotification {
  title: string
  message: string
  notification_data?: Record<string, unknown> | null
}

export function notificationHeading(notification: LocalizableNotification, t: Translate) {
  const data = notification.notification_data
  if (data?.kind === 'tender_sync') {
    const status = data.status
    return status === 'success'
      ? t('tenders.sync_notification_success_heading')
      : status === 'busy'
        ? t('tenders.sync_notification_busy_heading')
        : t('tenders.sync_notification_failed_heading')
  }
  if (data?.kind !== 'tender_match') return notification.title

  const searchName = typeof data.saved_search_name === 'string' ? data.saved_search_name : ''
  return t('tenders.notification_match_heading', { search: searchName })
}

export function notificationMessage(notification: LocalizableNotification, t: Translate) {
  const data = notification.notification_data
  if (data?.kind === 'tender_sync') {
    const status = data.status
    if (status === 'success') {
      const count = typeof data.tenders_processed === 'number' ? data.tenders_processed : 0
      return t('tenders.sync_notification_success_message', { count })
    }
    return status === 'busy'
      ? t('tenders.sync_notification_busy_message')
      : t('tenders.sync_notification_failed_message')
  }
  if (data?.kind !== 'tender_match') return notification.message

  const authority = typeof data.contracting_authority === 'string' ? data.contracting_authority : ''
  return authority
    ? t('tenders.notification_authority', { authority })
    : t('tenders.notification_match_body')
}
