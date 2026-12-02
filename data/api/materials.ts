import { mergePages } from '../../domain/materials'
import type { ApiClient } from './client'
import type { BotList, MaterialDetail, MaterialKind, MaterialsPage, MaterialsQuery } from './contract/bot-contract'
import type { LinkKind } from './contract/types'

export const createMaterialsApi = (api: ApiClient) => {
  const list = async (query: MaterialsQuery) => api.get<MaterialsPage>('materials', { query })

  // The `all` tab answers a preview with no cursor; a section tab follows its cursor for `count` pages.
  const pages = async (query: MaterialsQuery, count: number) => {
    const loaded: MaterialsPage[] = []
    let cursor: string | undefined
    for (let i = 0; i < count; i++) {
      const page = await list({ ...query, cursor })
      loaded.push(page)
      cursor = query.tab === 'all' ? undefined : (page.sections[0]?.nextCursor ?? undefined)
      if (cursor === undefined) break
    }
    return mergePages(loaded)
  }

  return {
    list,
    pages,
    get: (kind: MaterialKind, id: string) => api.get<MaterialDetail>(`materials/${kind}/${encodeURIComponent(id)}`),
    remove: (kind: MaterialKind, id: string) => api.delete(`materials/${kind}/${encodeURIComponent(id)}`),
    restore: (kind: MaterialKind, id: string) => api.post(`materials/${kind}/${encodeURIComponent(id)}/restore`),
    addLink: (body: { url: string; kind?: LinkKind; aiRead?: boolean }) => api.post('me/links', { body }),
    // `limit` rides beside `data` here, so the list is read from the whole envelope.
    bots: async () => (await api.envelope<BotList>('GET', 'bots')).data,
  }
}

export type MaterialsApi = ReturnType<typeof createMaterialsApi>
