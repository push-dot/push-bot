import type { Application } from '../../domain/applications'
import type { DocWire, OfferWire, PersonWire, PostingWire, QsSources } from '../../domain/quick-start'
import type { ApiClient } from './client'
import type { ListEnvelope } from './wire'

// fo-mobile features/chat api/fetchers.ts quickStartSources (9d2047a4). Lists answer `{data, page}`; a list is read from its data.
export const QUICK_START_SOURCE_LIMIT = 50
export const MENTION_BOOKMARK_LIMIT = 20
const HUB_PROFILE_KIND = 'HUB_PROFILE'

const limit = { limit: QUICK_START_SOURCE_LIMIT }

const list = async <T>(api: ApiClient, path: string, query: Record<string, string | number | boolean> = {}) =>
  (await api.envelope<ListEnvelope<T>>('GET', path, { query: { ...limit, ...query } })).data

export const createQuickStartApi = (api: ApiClient) => ({
  bookmarks: (max = QUICK_START_SOURCE_LIMIT) => list<PostingWire>(api, 'me/bookmarks', { limit: max }),
  applications: () => list<Application>(api, 'applications'),
  offers: () => list<OfferWire>(api, 'me/offers', { box: 'received' }),
  follows: () => list<PersonWire>(api, 'me/follows'),
  recent: () => list<PostingWire>(api, 'me/posting-views'),
  profile: () => api.get<{ careers: unknown[]; skills: string[] }>('me/profile'),
  documents: () => list<DocWire>(api, 'documents'),
  hubDocumentId: async () => (await list<DocWire>(api, 'documents', { kind: HUB_PROFILE_KIND, limit: 1 }))[0]?.id ?? '',
})

export type QuickStartApi = ReturnType<typeof createQuickStartApi>

export type SourceKey = keyof QsSources
