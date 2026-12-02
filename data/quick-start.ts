import {
  docChoices,
  HUB_DOC_ID,
  itemsOf,
  type MentionGroup,
  mentionGroups,
  NEEDS,
  NO_INPUT,
  pickedOf,
  type QsData,
  type QsSources,
  type QuickStart,
  quickStartOf,
  startOf,
} from '../domain/quick-start'
import type { Intent } from './api/contract/bot-contract'
import { MENTION_BOOKMARK_LIMIT, type QuickStartApi } from './api/quick-start'

export type QuickStartView = {
  loaded: boolean
  failed: boolean
  key: string
  title: string
  description: string
  layout: string
  action: string
  multi: boolean
  listLabel: string
  docLabel: string
  custom: string
  segments: string[]
  empties: string[]
  items: QsData['items']
  docs: { id: string; name: string }[]
}

export type StartReply = { ok: boolean }
type Post = (text: string, quick: { intent: Intent; documentId: string }) => void

export type StartArgs = { ids: string; url: string; chips: string; option: boolean; docId: string; task: string; custom: string }

const GONE = {
  loaded: false,
  failed: true,
  key: '',
  title: '',
  description: '',
  layout: '',
  action: '',
  multi: false,
  listLabel: '',
  docLabel: '',
  custom: '',
  segments: [],
  empties: [],
  items: [],
  docs: [],
} satisfies QuickStartView

const LOADERS: Record<keyof QsSources, (api: QuickStartApi) => Promise<unknown>> = {
  bookmarks: (api) => api.bookmarks(),
  recent: (api) => api.recent(),
  applications: (api) => api.applications(),
  offers: (api) => api.offers(),
  follows: (api) => api.follows(),
  profile: (api) => api.profile(),
}

// fo-mobile settledSources: a key whose every list failed fails; one list failing (the recent postings beside the bookmarks) leaves it out.
// The hub's profile is optional: its rows still draw without the counts.
const OPTIONAL = new Set(['hub'])

export const createQuickStarts = (api: QuickStartApi, now: () => Date) => {
  const loaded = new Map<string, QsData>()
  const at = (botId: string, key: string) => `${botId}/${key}`

  const sourcesOf = async (key: string): Promise<QsSources> => {
    const needs = NEEDS[key] ?? []
    const got = await Promise.allSettled(needs.map((k) => LOADERS[k](api)))
    const failed = got.filter((r) => r.status === 'rejected')
    if (needs.length > 0 && failed.length === needs.length && !OPTIONAL.has(key)) throw (failed[0] as PromiseRejectedResult).reason
    return Object.fromEntries(
      needs.map((k, i) => [k, got[i]?.status === 'fulfilled' ? (got[i] as PromiseFulfilledResult<unknown>).value : undefined]),
    ) as QsSources
  }

  const view = (qs: QuickStart, data: QsData, docs: QuickStartView['docs']): QuickStartView => ({
    loaded: true,
    failed: false,
    key: qs.key,
    title: qs.title,
    description: qs.description,
    layout: qs.layout,
    action: qs.action,
    multi: qs.multi,
    listLabel: qs.listLabel,
    docLabel: qs.docLabel,
    custom: qs.custom,
    ...data,
    docs,
  })

  return {
    clear: () => loaded.clear(),

    /** The sheet's rows for one quick start. A key that is not a sheet (or is unknown) answers a failed view. */
    read: async (botId: string, key: string): Promise<QuickStartView> => {
      const qs = quickStartOf(key)
      if (!qs || qs.instant) return GONE
      const [data, docs] = await Promise.all([
        sourcesOf(key).then((s) => itemsOf(key, s, now())),
        qs.docLabel ? api.documents().then(docChoices) : Promise.resolve([]),
      ])
      loaded.set(at(botId, key), data)
      return view(qs, data, docs)
    },

    /** Starts the chat: the first message and intent of the quick start, with the picked rows, link, chips or document. */
    send: async (botId: string, key: string, args: StartArgs, post: Post): Promise<StartReply> => {
      const known = loaded.get(at(botId, key)) ?? itemsOf(key, await sourcesOf(key), now())
      const picked = pickedOf(known.items, args.ids === '' ? [] : args.ids.split(','))
      const docId = args.docId || (quickStartOf(key)?.readsHub ? HUB_DOC_ID : '')
      const doc = docId === '' ? undefined : docChoices(docId === HUB_DOC_ID ? [] : await api.documents()).find((d) => d.id === docId)
      // fo-mobile still sends when the hub profile's id cannot be read: the server reads the hub profile by default.
      const documentId = docId === HUB_DOC_ID ? await api.hubDocumentId().catch(() => '') : (doc?.id ?? '')
      const sent = startOf(key, {
        ...NO_INPUT,
        picked,
        url: args.url,
        chips: args.chips === '' ? [] : args.chips.split(','),
        option: args.option,
        doc: doc?.name ?? '',
        documentId,
        task: args.task,
        custom: args.custom,
      })
      if (!sent) return { ok: false }
      post(sent.message, { intent: sent.intent, documentId: sent.documentId })
      return { ok: true }
    },
  }
}

// fo-mobile useMentionGroups reads the three lists apart: one that fails leaves its group out, the others still list.
// All three failing rejects, so the caller closes the list and reads again instead of keeping empty groups.
export const loadMentionGroups = async (api: QuickStartApi, now: number): Promise<MentionGroup[]> => {
  const [postings, docs, links] = await Promise.allSettled([api.bookmarks(MENTION_BOOKMARK_LIMIT), api.documents(), api.links()])
  if (postings.status === 'rejected' && docs.status === 'rejected' && links.status === 'rejected') throw postings.reason
  const ok = <T>(r: PromiseSettledResult<T[]>): T[] => (r.status === 'fulfilled' ? r.value : [])
  return mentionGroups({ postings: ok(postings), docs: ok(docs), links: ok(links) }, now)
}
