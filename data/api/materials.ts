import { mergePages } from '../../domain/materials'
import type { ApiClient } from './client'
import type { BotList, MaterialDetail, MaterialKind, MaterialsPage, MaterialsQuery } from './contract/bot-contract'
import type { LinkKind } from './contract/types'

type Envelope<T> = { data: T }

export const createMaterialsApi = (api: ApiClient) => {
  const list = async (query: MaterialsQuery) => (await api.get<Envelope<MaterialsPage>>('materials', { query })).data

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
    get: async (kind: MaterialKind, id: string) => (await api.get<Envelope<MaterialDetail>>(`materials/${kind}/${encodeURIComponent(id)}`)).data,
    remove: (kind: MaterialKind, id: string) => api.delete<void>(`materials/${kind}/${encodeURIComponent(id)}`),
    restore: async (kind: MaterialKind, id: string) => void (await api.post<Envelope<unknown>>(`materials/${kind}/${encodeURIComponent(id)}/restore`)),
    addLink: async (body: { url: string; kind?: LinkKind; aiRead?: boolean }) => void (await api.post<Envelope<unknown>>('me/links', { body })),
    bots: async () => (await api.get<BotList>('bots')).data,
  }
}

export type MaterialsApi = ReturnType<typeof createMaterialsApi>
