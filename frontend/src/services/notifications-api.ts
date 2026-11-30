import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'

export interface NotificationRecord {
  id: string
  title: string
  message: string
  notification_data?: Record<string, unknown> | null
  created_at: string
  read_at: string | null
}

export const notificationsApi = {
  async list(): Promise<NotificationRecord[]> {
    const response = await axios.get<{ notifications: NotificationRecord[] }>(
      endpoints.notifications.list,
    )
    return response.data.notifications
  },
}
