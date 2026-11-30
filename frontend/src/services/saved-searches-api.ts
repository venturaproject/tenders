import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'

export interface SavedTenderSearch {
  id: string
  name: string
  filters: Record<string, string>
  alerts_enabled: boolean
  created_at: string
  updated_at: string
}

export interface SaveTenderSearchInput {
  name: string
  filters: Record<string, string>
  alerts_enabled: boolean
}

export const savedSearchesApi = {
  async list(): Promise<SavedTenderSearch[]> {
    const response = await axios.get<{ items: SavedTenderSearch[] }>(endpoints.savedSearches.list)
    return response.data.items
  },
  async create(input: SaveTenderSearchInput): Promise<SavedTenderSearch> {
    const response = await axios.post<{ item: SavedTenderSearch }>(endpoints.savedSearches.create, input)
    return response.data.item
  },
  async update(id: string, input: SaveTenderSearchInput): Promise<SavedTenderSearch> {
    const response = await axios.put<{ item: SavedTenderSearch }>(endpoints.savedSearches.detail(id), input)
    return response.data.item
  },
  async remove(id: string): Promise<void> {
    await axios.delete(endpoints.savedSearches.detail(id))
  },
}
