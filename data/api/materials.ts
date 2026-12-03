import { createBotsApi } from './bots'
import type { ApiClient } from './client'
import type { MaterialDetail, MaterialKind, MaterialsPage, MaterialsQuery } from './contract/bot-contract'
import type { LinkKind } from './contract/types'

export const createMaterialsApi = (api: ApiClient) => {
  const list = async (query: MaterialsQuery) => api.get<MaterialsPage>('materials', { query })

  return {
    list,
    get: (kind: MaterialKind, id: string) => api.get<MaterialDetail>(`materials/${kind}/${encodeURIComponent(id)}`),
    remove: (kind: MaterialKind, id: string) => api.delete(`materials/${kind}/${encodeURIComponent(id)}`),
    restore: (kind: MaterialKind, id: string) => api.post(`materials/${kind}/${encodeURIComponent(id)}/restore`),
    addLink: (body: { url: string; kind?: LinkKind; aiRead?: boolean }) => api.post('me/links', { body }),
    bots: async () => (await createBotsApi(api).list()).data,
  }
}

export type MaterialsApi = ReturnType<typeof createMaterialsApi>
