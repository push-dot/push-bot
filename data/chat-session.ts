import { type ChatAction, type ChatRow, type ChatState, emptyChat, messageIdsOf, reduce, restoreTurns, rowsOf, type ThreadView, threadOf } from '../domain/chat'
import { cancelRun, clearChat, fetchTranscript, followRequest, type StreamRequest, sendRequest } from './api/chat'
import type { ApiClient } from './api/client'
import type { AttachmentRef, MaterialKind, SendBody, Turn } from './api/contract/bot-contract'
import type { AttachmentStage } from './attachments'
import { chatActionOf } from './stream/chat-stream'
import type { ExactStreamEvent } from './stream/exact-stream'

export type ChatView = ThreadView & { version: number }

export type OlderView = { rows: ChatRow[]; hasMore: boolean; focusId: string }

export type StreamFetch = (url: string, init: RequestInit & { exactStream: (event: ExactStreamEvent) => ChatView }) => Promise<unknown>

export type ChatSessionDeps = { api: ApiClient; stage: AttachmentStage; fetch: StreamFetch; now: () => number }

type Session = {
  state: ChatState
  version: number
  pending: SendBody | null
  opened: Promise<void> | null
  newest: Turn[]
  older: Turn[]
  olderPages: number
  cursor: string | null
  sent: number
  loaded: boolean
}

const fresh = (): Session => ({
  state: emptyChat,
  version: 0,
  pending: null,
  opened: null,
  newest: [],
  older: [],
  olderPages: 0,
  cursor: null,
  sent: 0,
  loaded: false,
})

const MATERIAL_KINDS: readonly string[] = ['file', 'document', 'posting', 'link'] satisfies MaterialKind[]

const refOf = ({ kind, id }: { kind: string; id: string }): AttachmentRef[] => (MATERIAL_KINDS.includes(kind) ? [{ kind: kind as MaterialKind, id }] : [])

// One chat per bot, kept between the screen's reads: the stream answer, the paging answer and the mutations all
// change it here, and every answer reads its view from it. The stream resource is the only one that opens streams.
export const createChatSessions = ({ api, stage, fetch, now }: ChatSessionDeps) => {
  const sessions = new Map<string, Session>()
  const of = (botId: string) => {
    let s = sessions.get(botId)
    if (!s) {
      s = fresh()
      sessions.set(botId, s)
    }
    return s
  }

  const dispatch = (s: Session, action: ChatAction) => {
    s.state = reduce(s.state, action)
    s.version += 1
  }

  const view = (s: Session): ChatView => ({ ...threadOf(s.state), version: s.version })

  const stream = (s: Session, req: StreamRequest) =>
    fetch(req.url, {
      ...req.init,
      exactStream: (event) => {
        const action = chatActionOf(event)
        if (action) dispatch(s, action)
        return view(s)
      },
    })

  const follow = async (botId: string, s: Session, turn: string | null, after: number, renew: boolean) => {
    const token = renew ? await api.renewToken() : await api.freshToken()
    dispatch(s, { type: 'follow', turn, after, at: now() })
    return stream(s, followRequest(api, botId, after, token))
  }

  const open = async (botId: string, s: Session) => {
    let done = () => {}
    s.opened = new Promise<void>((resolve) => {
      done = resolve
    })
    try {
      const page = await fetchTranscript(api, botId, null)
      s.newest = page.data
      if (s.olderPages === 0) s.cursor = page.page.hasMore ? page.page.nextCursor : null
      s.state = restoreTurns(page.data, page.live)
      s.loaded = true
      s.version += 1
      if (page.live) return follow(botId, s, page.live.turnId, page.live.lastSeq, false)
      return view(s)
    } finally {
      done()
    }
  }

  const turnsShown = (s: Session) => {
    const newest = new Set(s.newest.map((t) => t.id))
    return s.older.filter((t) => !newest.has(t.id))
  }

  const focusOf = (s: Session, rows: ChatRow[], want: string) => {
    if (want === '') return ''
    if (rows.some((r) => r.id === want)) return want
    const turn = [...s.newest, ...s.older].find((t) => messageIdsOf(t).includes(want))
    return turn ? (rows.find((r) => r.id.startsWith(`${turn.id}:`))?.id ?? '') : ''
  }

  return {
    /** The stream resource's answer. `step` 0 opens the chat; later steps run what the last action left. */
    thread: async (botId: string, step: number): Promise<ChatView | unknown> => {
      const s = of(botId)
      if (step === 0 || !s.loaded || s.state.link.phase === 'reload') return open(botId, s)
      if (s.pending) {
        const body = s.pending
        s.pending = null
        return stream(s, sendRequest(api, botId, body, await api.freshToken()))
      }
      const link = s.state.link
      if (link.phase === 'resume') return follow(botId, s, link.turn, link.seq, link.refresh)
      return view(s)
    },

    send: (botId: string, text: string): ChatView => {
      const s = of(botId)
      const attachments = stage.take(botId).flatMap(refOf)
      s.sent += 1
      dispatch(s, { type: 'send', id: `local-${s.sent}`, text, at: now() })
      s.pending = { text, ...(attachments.length ? { attachments } : {}) }
      return view(s)
    },

    stop: async (botId: string): Promise<ChatView> => {
      const s = of(botId)
      const result = await cancelRun(api, botId)
      dispatch(s, { type: 'stopped', resumable: result.resumable })
      return view(s)
    },

    clear: async (botId: string): Promise<ChatView> => {
      await clearChat(api, botId)
      const s = fresh()
      s.version = of(botId).version + 1
      s.loaded = true
      sessions.set(botId, s)
      return view(s)
    },

    /** Pages older than the first, as many as `pages` asks, and more until `want` (a message id) is among them. */
    older: async (botId: string, pages: number, want: string): Promise<OlderView> => {
      const s = of(botId)
      await s.opened
      const found = () => focusOf(s, [...rowsOf(restoreTurns(turnsShown(s)).items), ...rowsOf(s.state.items)], want) !== ''
      while (s.cursor !== null && (s.olderPages < pages || (want !== '' && !found()))) {
        const page = await fetchTranscript(api, botId, s.cursor)
        s.older = [...s.older, ...page.data]
        s.cursor = page.page.hasMore ? page.page.nextCursor : null
        s.olderPages += 1
      }
      const rows = rowsOf(restoreTurns(turnsShown(s)).items)
      return { rows, hasMore: s.cursor !== null, focusId: focusOf(s, [...rows, ...rowsOf(s.state.items)], want) }
    },

    /** A different person signed in or out: every chat starts over. */
    clearAll: () => sessions.clear(),
  }
}

export type ChatSessions = ReturnType<typeof createChatSessions>
