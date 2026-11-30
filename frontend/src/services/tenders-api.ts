import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'

export const tendersApi = {
  async search<T>(params: URLSearchParams): Promise<T> {
    const response = await axios.get<T>(`${endpoints.tenders.list}?${params.toString()}`)
    return response.data
  },
  async overview<T>(): Promise<T> {
    const response = await axios.get<T>(endpoints.tenders.overview)
    return response.data
  },
  async recent<T>(limit = 6): Promise<T> {
    const response = await axios.get<T>(`${endpoints.tenders.list}?limit=${limit}&include_total=false`)
    return response.data
  },
  async requestManualSync(): Promise<void> {
    await axios.post(endpoints.tenders.syncNow)
  },
  async exportExcel(sourceIds: string[], language: 'es' | 'en'): Promise<void> {
    const response = await axios.post(endpoints.tenders.export, {
      source_ids: sourceIds,
      language,
    }, { responseType: 'blob' })
    const url = URL.createObjectURL(response.data as Blob)
    const link = document.createElement('a')
    link.href = url
    link.download = language === 'es' ? 'licitaciones.xlsx' : 'tenders.xlsx'
    document.body.appendChild(link)
    link.click()
    link.remove()
    URL.revokeObjectURL(url)
  },
}
