import {
  type ChatAction,
  type ChatRow,
  type ChatState,
  emptyChat,
  fail,
  messageIdsOf,
  reduce,
  restoreTurns,
  rowsOf,
  type ServerError,
  STREAM_ERROR,
  type ThreadView,
  threadOf,
} from '../domain/chat'
import { DomainError } from '../domain/errors'
import { cancelRun, clearChat, fetchTranscript, followRequest, type StreamRequest, sendRequest } from './api/chat'
import type { ApiClient } from './api/client'
import type { AttachmentRef, MaterialKind, SendBody, Turn } from './api/contract/bot-contract'
import type { AttachmentStage } from './attachments'
import { chatActionOf } from './stream/chat-stream'
import type { ExactStreamEvent } from './stream/exact-stream'

/** `sending`: a POST waits for the next step. `flushable`: a queued message may go now. `stopError`: why a stop failed. */
export type ChatView = ThreadView & { version: number; sending: boolean; flushable: boolean; stopError: string }

// fo-mobile features/chat/constants.ts (9d2047a4).
export const STOP_COPY = { forbidden: '다른 담당자가 시작한 작업이라 멈출 수 없어요', failed: '멈추지 못했어요. 한 번 더 눌러 주세요' } as const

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
  held: SendBody[]
  stream: number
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
  held: [],
  stream: 0,
})

const MATERIAL_KINDS: readonly string[] = ['file', 'document', 'posting', 'link'] satisfies MaterialKind[]

const errorOf = (e: unknown): ServerError =>
  e instanceof DomainError && e.failure.kind !== 'network'
    ? { code: e.failure.code, message: e.failure.message }
    : { code: STREAM_ERROR.lost, message: String(e) }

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

  const queuedRows = (s: Session): ChatRow[] =>
    s.held.map((b, i) => ({ id: `queued-${s.sent + i}`, kind: 'queued', text: b.text, blocks: [], sources: [], surfaceKind: '', url: '' }))

  const idle = (s: Session) => s.state.run.phase === 'idle'

  const view = (s: Session, stopError = ''): ChatView => {
    const thread = threadOf(s.state)
    return {
      ...thread,
      rows: [...thread.rows, ...queuedRows(s)],
      version: s.version,
      sending: s.pending !== null,
      // fo-mobile sends the next held message when a run ends, not after a stop (the stop releases nothing).
      flushable: s.held.length > 0 && s.pending === null && s.state.run.phase === 'idle' && !s.state.run.interrupted,
      stopError,
    }
  }

  // Only the newest stream may change the chat: a stream let go (a stop, a new step) is ignored if it maps again.
  const stream = (s: Session, req: StreamRequest) => {
    s.stream += 1
    const mine = s.stream
    return fetch(req.url, {
      ...req.init,
      exactStream: (event) => {
        const action = chatActionOf(event)
        if (action && mine === s.stream) dispatch(s, action)
        return view(s)
      },
    })
  }

  const launch = (s: Session, body: SendBody) => {
    s.sent += 1
    dispatch(s, { type: 'send', id: `local-${s.sent}`, text: body.text, at: now() })
    s.pending = body
  }

  const failWith = (s: Session, error: ServerError) => {
    s.state = fail(s.state, error)
    s.version += 1
    return view(s)
  }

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
      if (step === 0 || !s.loaded) return open(botId, s)
      // A failed token renewal or reread must end in a state the reducer can act on, never a run stuck on 생각 중.
      if (s.state.link.phase === 'reload') return open(botId, s).catch((e) => failWith(s, errorOf(e)))
      if (s.pending) {
        const body = s.pending
        s.pending = null
        let token: string | null
        try {
          token = await api.freshToken()
        } catch (e) {
          return failWith(s, errorOf(e))
        }
        // The stream's fetch must run in this answer's own turn (after an await), not in a callback.
        return stream(s, sendRequest(api, botId, body, token))
      }
      const link = s.state.link
      if (link.phase === 'resume') {
        return follow(botId, s, link.turn, link.seq, link.refresh).catch(() => {
          dispatch(s, { type: 'closed', reason: { kind: 'ended' } })
          return view(s)
        })
      }
      return view(s)
    },

    /** fo-mobile `send`: while a run works (or others wait), the message is held and shown as queued. */
    send: (botId: string, text: string): ChatView => {
      const s = of(botId)
      const attachments = stage.take(botId).flatMap(refOf)
      const body: SendBody = { text, ...(attachments.length ? { attachments } : {}) }
      if (s.pending === null && s.state.run.phase !== 'running' && s.held.length === 0) launch(s, body)
      else {
        s.held.push(body)
        s.version += 1
        const next = s.pending === null && idle(s) ? s.held.shift() : undefined
        if (next) launch(s, next)
      }
      return view(s)
    },

    /** Sends the oldest held message once nothing runs. */
    flush: (botId: string): ChatView => {
      const s = of(botId)
      const next = s.pending === null && idle(s) ? s.held.shift() : undefined
      if (next) launch(s, next)
      return view(s)
    },

    /** fo-mobile `stop`: a 409 means the run already ended, so the stop is done; a 403 is someone else's run. */
    stop: async (botId: string): Promise<ChatView> => {
      const s = of(botId)
      try {
        const result = await cancelRun(api, botId)
        s.stream += 1
        dispatch(s, { type: 'stopped', resumable: result.resumable })
        return view(s)
      } catch (e) {
        const kind = e instanceof DomainError ? e.failure.kind : 'unknown'
        if (kind !== 'conflict') return view(s, kind === 'forbidden' ? STOP_COPY.forbidden : STOP_COPY.failed)
        s.stream += 1
        dispatch(s, { type: 'stopped', resumable: false })
        return view(s)
      }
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
