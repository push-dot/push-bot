import { answerBody, approvalPath, type ModelEdit } from '../domain/a2ui'
import {
  type ChatAction,
  type ChatRow,
  type ChatState,
  emptyChat,
  fail,
  markRow,
  messageIdsOf,
  reduce,
  restoreTurns,
  rowsOf,
  type ServerError,
  STREAM_ERROR,
  type ThreadView,
  textRow,
  threadOf,
  UPLOAD_ERROR,
} from '../domain/chat'
import { DomainError } from '../domain/errors'
import { type Picked, uploadFailureKind } from '../domain/files'
import { answerCard } from './api/a2ui'
import { createAuthApi } from './api/auth'
import { cancelRun, clearChat, fetchTranscript, followRequest, type StreamRequest, sendRequest } from './api/chat'
import type { ApiClient } from './api/client'
import type { AttachmentRef, Intent, MaterialKind, SendBody, Turn } from './api/contract/bot-contract'
import { type AttachmentStage, MAX_ATTACHMENTS } from './attachments'
import { chatActionOf } from './stream/chat-stream'
import type { ExactStreamEvent } from './stream/exact-stream'
import type { UploadFs } from './upload/source'

/** `sending`: a POST waits for the next step. `flushable`: a queued message may go now. `stopError`: why a stop failed. */
export type ChatView = ThreadView & {
  version: number
  sending: boolean
  flushable: boolean
  stopError: string
  /** The server wants the reference-data consent before it takes the held message (fo-mobile ConsentPromptListener). */
  consent: boolean
  /** A run ended with no sources in its done frame: the next step reads them from the transcript. */
  reread: boolean
}

const CONSENT_REQUIRED = 'CONSENT_REQUIRED'

// fo-mobile features/chat/constants.ts (9d2047a4).
export const STOP_COPY = { forbidden: '다른 담당자가 시작한 작업이라 멈출 수 없어요', failed: '멈추지 못했어요. 한 번 더 눌러 주세요' } as const

/** How many pages beyond the asked ones the search for a message reads before it gives up (fo-mobile has no `?at=`). */
export const WANT_PAGES = 20

export type OlderView = { rows: ChatRow[]; hasMore: boolean; focusId: string }

export type MarkedView = { rows: ChatRow[] }

export type StreamFetch = (url: string, init: RequestInit & { exactStream: (event: ExactStreamEvent) => ChatView }) => Promise<unknown>

/** Sends a picked file to `POST sources` and answers its id (data/upload). It reads the file through the answer's `storage`. */
export type Upload = (fs: UploadFs, file: Picked) => Promise<string>

export type ChatSessionDeps = { api: ApiClient; stage: AttachmentStage; fetch: StreamFetch; now: () => number; upload?: Upload }

/** A message on its way: the body, a picked file that goes up just before it (fo-mobile withUpload), and the names
 * of what goes with it for the bubble's chip (fo-mobile nameOf). */
type Outgoing = SendBody & { file?: Picked; chips?: string[] }

type Session = {
  state: ChatState
  version: number
  pending: Outgoing | null
  opened: Promise<void> | null
  newest: Turn[]
  older: Turn[]
  olderPages: number
  cursor: string | null
  sent: number
  loaded: boolean
  held: Outgoing[]
  stream: number
  /** The message the last POST carried, kept so a consent refusal can send it again. */
  inflight: Outgoing | null
  /** That POST's Idempotency-Key: the resend after a 401 carries it again, so the message runs once. */
  inflightKey: string
  /** The refused message that waits for the consent; null when nothing waits. */
  consent: Outgoing | null
  /** Row ids that were there when the chat opened: only later rows play the appear animation. */
  known: Set<string>
  answer: { surfaceId: string; optionId: string; optionIds: string[] } | null
  seen: number
  cards: Map<string, ModelEdit[]>
  /** The turn whose sources the next step reads (see ChatView.reread). */
  reread: string | null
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
  inflight: null,
  inflightKey: '',
  consent: null,
  known: new Set(),
  answer: null,
  seen: 0,
  cards: new Map(),
  reread: null,
})

const MATERIAL_KINDS: readonly string[] = ['file', 'document', 'posting', 'link'] satisfies MaterialKind[]

const errorOf = (e: unknown): ServerError =>
  e instanceof DomainError && e.failure.kind !== 'network'
    ? { code: e.failure.code, message: e.failure.message }
    : { code: STREAM_ERROR.lost, message: String(e) }

const isConsentRefusal = (action: ChatAction) => action.type === 'closed' && action.reason.kind === 'rejected' && action.reason.error.code === CONSENT_REQUIRED

const refOf = ({ kind, id }: { kind: string; id: string }): AttachmentRef[] => (MATERIAL_KINDS.includes(kind) ? [{ kind: kind as MaterialKind, id }] : [])

// One chat per bot, kept between the screen's reads: the stream answer, the paging answer and the mutations all
// change it here, and every answer reads its view from it. The stream resource is the only one that opens streams.
export const createChatSessions = ({ api, stage, fetch, now, upload }: ChatSessionDeps) => {
  const auth = createAuthApi(api)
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

  const queuedRows = (s: Session): ChatRow[] => s.held.map((b, i) => ({ ...textRow(`queued-${s.sent + i}`, 'queued', b.text), live: true }))

  const idle = (s: Session) => s.state.run.phase === 'idle'

  const view = (s: Session, stopError = ''): ChatView => {
    const thread = threadOf(s.state, now(), s.cards)
    return {
      ...thread,
      rows: [...thread.rows.map((r) => (s.known.has(r.id) ? r : { ...r, live: true })), ...queuedRows(s)],
      version: s.version,
      sending: s.pending !== null || s.answer !== null,
      // fo-mobile sends the next held message when a run ends, not after a stop (the stop releases nothing).
      flushable: s.held.length > 0 && s.pending === null && s.consent === null && s.state.run.phase === 'idle' && !s.state.run.interrupted,
      stopError,
      consent: s.consent !== null,
      reread: s.reread !== null,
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
        if (action && mine === s.stream) {
          if (action.type === 'frame' && action.event.seq !== undefined) s.seen = Math.max(s.seen, action.event.seq)
          if (s.inflight && isConsentRefusal(action)) {
            s.consent = s.inflight
            s.inflight = null
            dispatch(s, { type: 'paused' })
          } else dispatch(s, action)
          // push-be's live done frame carries no sources (gateway frameOf); the stored turn has them.
          if (action.type === 'frame' && action.event.type === 'done' && action.event.sources === undefined && !action.event.awaiting && action.event.turn)
            s.reread = action.event.turn
        }
        return view(s)
      },
    })
  }

  const launch = (s: Session, body: Outgoing) => {
    // fo-mobile send: a typed message is the free answer to the waiting card, so the card closes with no pick.
    if (s.state.run.phase === 'awaiting' && s.state.run.surfaceId) dispatch(s, { type: 'answer', surfaceId: s.state.run.surfaceId, picked: [], at: now() })
    s.sent += 1
    dispatch(s, { type: 'send', id: `local-${s.sent}`, text: body.text, at: now(), ...(body.chips ? { chips: body.chips } : {}) })
    s.pending = body
  }

  const failWith = (s: Session, error: ServerError) => {
    s.state = fail(s.state, error)
    s.version += 1
    return view(s)
  }

  const follow = async (botId: string, s: Session, turn: string | null, after: number | null, renew: boolean) => {
    const token = renew ? await api.renewToken() : await api.freshToken()
    dispatch(s, { type: 'follow', turn, after, at: now() })
    return stream(s, followRequest(api, botId, after, token))
  }

  // fo-mobile resolveEvents: 202 follows the resumed run, 200 ends it, a refusal reopens the card with its error.
  const postAnswer = async (botId: string, s: Session, a: NonNullable<Session['answer']>) => {
    s.answer = null
    const mine = s.stream
    // A stop (it moves s.stream) or a clear (a new session) while the POST was out lets its reply go, as fo-mobile's abort does.
    const stale = () => mine !== s.stream || sessions.get(botId) !== s
    try {
      const { resumed } = await answerCard(api, approvalPath(botId, a.surfaceId), answerBody(a.optionId, a.optionIds))
      if (stale()) return view(of(botId))
      // Unknown position (a chat reopened on a waiting card) follows the run from its start.
      if (resumed) return follow(botId, s, null, s.seen > 0 ? s.seen : null, false)
      dispatch(s, { type: 'answerDone' })
    } catch (e) {
      if (stale()) return view(of(botId))
      const error = e instanceof DomainError ? { code: e.failure.code, message: e.failure.message } : { code: STREAM_ERROR.lost, message: String(e) }
      dispatch(s, { type: 'reopen', surfaceId: a.surfaceId, error })
    }
    return view(s)
  }

  // push-fe api-client `send`'s 401 retry, for the send stream: renew the token, then the same body and key once more.
  const resend = async (botId: string, s: Session, body: SendBody) => {
    let token: string | null
    try {
      token = await api.renewToken()
    } catch (e) {
      return failWith(s, errorOf(e))
    }
    // A stop, a clear or a sign-out while the token renewed lets the message go, as postAnswer's stale() does.
    if (s.state.link.phase !== 'resend' || sessions.get(botId) !== s) return view(of(botId))
    dispatch(s, { type: 'resent' })
    return stream(s, sendRequest(api, botId, body, token, s.inflightKey))
  }

  const open = async (botId: string, s: Session) => {
    let done = () => {}
    s.opened = new Promise<void>((resolve) => {
      done = resolve
    })
    try {
      const page = await fetchTranscript(api, botId, null)
      s.seen = page.live?.lastSeq ?? s.seen
      // fo-mobile restore: the reread page starts paging over, as turns newer than the old first page may push some of it
      // past this one. The older resource reads again after every chat answer and pages back as far as it was.
      s.newest = page.data
      s.older = []
      s.olderPages = 0
      s.cursor = page.page.hasMore ? page.page.nextCursor : null
      s.state = restoreTurns(page.data, page.live)
      s.known = new Set(rowsOf(s.state.items).map((r) => r.id))
      s.loaded = true
      s.version += 1
      if (page.live) return follow(botId, s, page.live.turnId, page.live.lastSeq, false)
      return view(s)
    } finally {
      done()
    }
  }

  const rereadSources = async (botId: string, s: Session, turn: string) => {
    s.reread = null
    try {
      const page = await fetchTranscript(api, botId, null)
      const sources = page.data.find((t) => t.id === turn)?.assistant?.sources ?? []
      if (sessions.get(botId) === s) dispatch(s, { type: 'sources', turn, sources })
    } catch {
      // The sources show on the next open; the answer itself is already drawn.
    }
    s.version += 1
    return view(s)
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
    thread: async (botId: string, step: number, fs?: UploadFs): Promise<ChatView | unknown> => {
      const s = of(botId)
      if (step === 0 || !s.loaded) return open(botId, s)
      // A failed token renewal or reread must end in a state the reducer can act on, never a run stuck on 생각 중.
      if (s.state.link.phase === 'reload') return open(botId, s).catch((e) => failWith(s, errorOf(e)))
      if (s.answer) return postAnswer(botId, s, s.answer)
      if (s.state.link.phase === 'resend' && s.inflight) return resend(botId, s, s.inflight)
      if (s.pending) {
        const { file, chips, ...sent } = s.pending
        s.pending = null
        // A stop moves s.stream: a send made right after it reopens the link, so the phase alone cannot tell this message was stopped.
        const mine = s.stream
        let body: SendBody = sent
        if (file) {
          try {
            if (!upload || !fs) throw new Error('no upload')
            body = { ...sent, attachments: [...(sent.attachments ?? []), { kind: 'file', id: await upload(fs, file) }] }
          } catch (e) {
            const failure = e instanceof DomainError ? e.failure : null
            return failWith(s, { code: UPLOAD_ERROR[uploadFailureKind(failure?.status ?? 0, failure?.details?.reason)], message: String(e) })
          }
        }
        let token: string | null
        try {
          token = await api.freshToken()
        } catch (e) {
          return failWith(s, errorOf(e))
        }
        // A stop, a clear or a sign-out while the file went up or the token renewed lets the message go, as postAnswer's stale() does.
        if (s.stream !== mine || s.state.link.phase !== 'open' || sessions.get(botId) !== s) return view(of(botId))
        s.inflight = body
        s.inflightKey = api.newKey()
        // The stream's fetch must run in this answer's own turn (after an await), not in a callback.
        return stream(s, sendRequest(api, botId, body, token, s.inflightKey))
      }
      const link = s.state.link
      if (link.phase === 'resume') {
        return follow(botId, s, link.turn, link.seq, link.refresh).catch(() => {
          dispatch(s, { type: 'closed', reason: { kind: 'ended' } })
          return view(s)
        })
      }
      if (s.reread) return rereadSources(botId, s, s.reread)
      return view(s)
    },

    /** fo-mobile `send`: while a run works (or others wait), the message is held and shown as queued. */
    send: (botId: string, text: string, quick?: { intent: Intent; documentId: string }): ChatView => {
      const s = of(botId)
      const staged = stage.take(botId)
      const file = staged.find((a) => a.file)?.file
      // A quick start's document always goes: the cap drops a staged material, never the document it asks about.
      const asked = quick?.documentId ? refOf({ kind: 'document', id: quick.documentId }) : []
      const attachments = [...staged.flatMap(refOf).slice(0, MAX_ATTACHMENTS - asked.length), ...asked]
      const body: Outgoing = {
        text,
        ...(quick ? { intent: quick.intent } : {}),
        ...(attachments.length ? { attachments } : {}),
        ...(file ? { file } : {}),
        ...(staged.length ? { chips: staged.map((a) => a.title) } : {}),
      }
      if (s.pending === null && s.state.run.phase !== 'running' && s.held.length === 0 && s.consent === null) launch(s, body)
      else {
        s.held.push(body)
        s.version += 1
        const next = s.pending === null && s.consent === null && idle(s) ? s.held.shift() : undefined
        if (next) launch(s, next)
      }
      return view(s)
    },

    /** fo-mobile answerSurface: only the card the run waits on answers; it closes now and the next step posts it. */
    answer: (botId: string, surfaceId: string, optionId: string, optionIds: string[]): ChatView => {
      const s = of(botId)
      if (s.state.run.phase !== 'awaiting' || s.state.run.surfaceId !== surfaceId || s.answer) return view(s)
      dispatch(s, { type: 'answer', surfaceId, picked: optionIds.length > 0 ? optionIds : [optionId], at: now() })
      s.answer = { surfaceId, optionId, optionIds }
      return view(s)
    },

    /** What the person picked or typed in a card: data model writes the card's view replays (a later write to a path wins). */
    edit: (botId: string, surfaceId: string, edits: ModelEdit[]): ChatView => {
      const s = of(botId)
      const paths = new Set(edits.map((e) => e.path))
      s.cards.set(surfaceId, [...(s.cards.get(surfaceId) ?? []).filter((e) => !paths.has(e.path)), ...edits])
      s.version += 1
      return view(s)
    },

    /** Sends the oldest held message once nothing runs. */
    flush: (botId: string): ChatView => {
      const s = of(botId)
      const next = s.pending === null && s.consent === null && idle(s) ? s.held.shift() : undefined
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

    /** The person agreed: save the consent, then send the refused message again (fo-mobile releaseConsent). A failed save keeps it held for another try. */
    grant: async (botId: string): Promise<boolean> => {
      const s = of(botId)
      try {
        await auth.grantReference()
      } catch {
        return false
      }
      const held = s.consent
      s.consent = null
      if (held) {
        dispatch(s, { type: 'follow', turn: null, after: null, at: now(), send: true })
        s.pending = held
      } else s.version += 1
      return true
    },

    /** Whether the account still has to agree to the reference-data consent (fo-mobile ConsentSheet). */
    consentOff: async (): Promise<boolean> => (await auth.consents()).referenceData === false,

    /** Pages older than the first, as many as `pages` asks, and more until `want` (a message id) is among them. */
    older: async (botId: string, pages: number, want: string): Promise<OlderView> => {
      const s = of(botId)
      await s.opened
      const found = () => focusOf(s, [...rowsOf(restoreTurns(turnsShown(s)).items), ...rowsOf(s.state.items)], want) !== ''
      // A message the chat does not hold (a deleted one in `?at=`) stops the search after WANT_PAGES pages past `pages`.
      while (s.cursor !== null && (s.olderPages < pages || (want !== '' && s.olderPages < pages + WANT_PAGES && !found()))) {
        const cursor = s.cursor
        const page = await fetchTranscript(api, botId, cursor)
        // Another read (a second older, a reopen) moved the cursor while this page loaded: that page is already in, or stale.
        if (s.cursor !== cursor) continue
        s.older = [...s.older, ...page.data]
        s.cursor = page.page.hasMore ? page.page.nextCursor : null
        s.olderPages += 1
      }
      const rows = rowsOf(restoreTurns(turnsShown(s)).items)
      return { rows, hasMore: s.cursor !== null, focusId: focusOf(s, [...rows, ...rowsOf(s.state.items)], want) }
    },

    /** Every row with the find hits marked word by word; the `ordinal`th hit of the `want` message is the current one. */
    marked: async (botId: string, query: string, want: string, ordinal: number): Promise<MarkedView> => {
      const s = of(botId)
      await s.opened
      const olderRows = rowsOf(restoreTurns(turnsShown(s)).items)
      const newest = threadOf(s.state, now(), s.cards).rows.map((r) => (s.known.has(r.id) ? r : { ...r, live: true }))
      const focus = focusOf(s, [...olderRows, ...newest], want)
      return { rows: [...olderRows, ...newest].map((r) => markRow(r, query, r.id === focus ? ordinal : -1)).concat(queuedRows(s)) }
    },

    /** A different person signed in or out: every chat starts over. */
    clearAll: () => sessions.clear(),
  }
}

export type ChatSessions = ReturnType<typeof createChatSessions>
