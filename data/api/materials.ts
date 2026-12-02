import type { ApiClient } from './client'
import type { BotList, MaterialDetail, MaterialKind, MaterialsPage, MaterialsQuery } from './contract/bot-contract'
import type { LinkKind } from './contract/types'

type Envelope<T> = { data: T }

export const createMaterialsApi = (api: ApiClient) => ({
  list: async (query: MaterialsQuery) => (await api.get<Envelope<MaterialsPage>>('materials', { query })).data,
  get: async (kind: MaterialKind, id: string) => (await api.get<Envelope<MaterialDetail>>(`materials/${kind}/${encodeURIComponent(id)}`)).data,
  remove: (kind: MaterialKind, id: string) => api.delete<void>(`materials/${kind}/${encodeURIComponent(id)}`),
  restore: async (kind: MaterialKind, id: string) => void (await api.post<Envelope<unknown>>(`materials/${kind}/${encodeURIComponent(id)}/restore`)),
  addLink: async (body: { url: string; kind?: LinkKind; aiRead?: boolean }) => void (await api.post<Envelope<unknown>>('me/links', { body })),
  bots: async () => (await api.get<BotList>('bots')).data,
})

export type MaterialsApi = ReturnType<typeof createMaterialsApi>
