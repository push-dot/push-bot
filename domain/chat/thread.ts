import { type ModelEdit, type SurfaceView, surfaceView } from '../a2ui/view'
import { UPLOAD_COPY } from '../files'
import { type Block, type Line, splitBotText } from './bot-text'
import { STREAM_ERROR, UPLOAD_ERROR } from './constants'
import type { Attachment, ChatItem, ChatState, RunNotice } from './types'

// The view's picture of a chat: one row shape for every kind, so a Contract `for` draws the thread from one list.

export type RowKind = 'user' | 'bot' | 'notice' | 'surface' | 'file' | 'queued'

export type SourceLink = { key: string; title: string; path: string }

export type ChatRow = {
  id: string
  kind: RowKind
  text: string
  blocks: Block[]
  sources: SourceLink[]
  surfaceKind: string
  url: string
  /** A user row's text cut into plain and find-hit parts; empty unless the chat is being searched (domain/chat/marks.ts). */
  marked: Line
  /** A row that came in after the chat opened: it plays the appear animation (fo-mobile Appear). */
  live: boolean
  /** A Bot card's view model (components/a2ui), one element for a surface row, none for any other. */
  card: SurfaceView[]
  /** A profile change this bot line can put back (`PROFILE_UPDATE_TOOL`). */
  undo: string
}

/** What a card's view depends on beyond its messages: the run, and what the person picked or typed in it. */
export type CardContext = { edits: ReadonlyMap<string, readonly ModelEdit[]>; answerable: string; busy: boolean; newestResult: string }

const STILL: CardContext = { edits: new Map(), answerable: '', busy: false, newestResult: '' }

const cardOf = (surfaceId: string, kind: string, messages: string, ctx: CardContext) =>
  surfaceView({
    surfaceId,
    kind,
    messages,
    edits: ctx.edits.get(surfaceId) ?? [],
    interactive: ctx.answerable === surfaceId,
    busy: ctx.busy,
    newestResult: ctx.newestResult,
  })

export type Mascot = 'idle' | 'think' | 'work' | 'help'

export type LinkPhase = ChatState['link']['phase']

export type ThreadView = {
  rows: ChatRow[]
  running: boolean
  status: string
  mascot: Mascot
  link: LinkPhase
  delayMs: number
  refresh: boolean
  /** Seconds the run has worked, for the status line's tail; -1 when the line shows none. */
  elapsed: number
  /** The surface that takes an answer now, "" when none (fo-mobile `waiting`). */
  answerable: string
  /** The newest result surface: only it may send 내 서류에 저장해 줘. */
  newestResult: string
}

export const COPY = {
  think: '생각 중',
  queue: '순서를 기다리는 중',
  stopResumable: '작업을 중지했어요. 어떻게 할지 알려 주세요.',
  stopDropped: '중지했어요. 고치던 내용은 반영하지 않았어요.',
  defaultError: '작업을 이어가지 못했어요. 다시 보내 주세요.',
} as const

const SECONDS_PER_MINUTE = 60

const USAGE_BODY = '이번 달 사용량을 모두 썼어요.'

const ERROR_TEXT: Record<string, string> = {
  FEATURE_DISABLED: USAGE_BODY,
  INSUFFICIENT_CREDITS: USAGE_BODY,
  PLAN_REQUIRED: '플랜을 올리면 쓸 수 있어요.',
  QUEUE_BUSY: '지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.',
  APPROVAL_ALREADY_RESOLVED: '이미 답한 요청이에요.',
  APPROVAL_EXPIRED: '시간이 지나서 답할 수 없어요. 다시 보내 주세요.',
  NOT_CONFIGURED: '지금은 Bot을 쓸 수 없어요. 잠시 뒤에 다시 해 주세요.',
  // fo-mobile UPLOAD_ERROR_TEXT, and its words for a file push-be refuses or finds too large.
  [UPLOAD_ERROR.failed]: `${UPLOAD_COPY.failed.title}. ${UPLOAD_COPY.failed.body}`,
  [UPLOAD_ERROR.rejected]: `${UPLOAD_COPY.rejected.title}. ${UPLOAD_COPY.rejected.chat}`,
  [UPLOAD_ERROR.tooBig]: `${UPLOAD_COPY.tooBig.title}. ${UPLOAD_COPY.tooBig.body}`,
}

const STORED_THINKING = new Set(['생각 중', '생각하는 중…'])

// fo-mobile adds DISCONNECT_REASON to a run the stream lost, as an error notice.
const LOST_TEXT = '작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?'

const QUEUE_BUSY = 'QUEUE_BUSY'

const BILLING_LOCKED = 'BILLING_LOCKED'

const BUSY_PREFIX = '지금 요청이 많아요.'

const BILLING_PREFIX = '결제 정보를 정리하고 있어요.'

const RETRY_SUFFIX = '초 뒤에 다시 보내 주세요.'

const retryAfterOf = (details: unknown) => {
  const sec = typeof details === 'object' && details !== null && 'retryAfterSec' in details ? details.retryAfterSec : undefined
  return typeof sec === 'number' && sec > 0 ? Math.ceil(sec) : 0
}

const reasonOf = (details: unknown) => (typeof details === 'object' && details !== null && 'reason' in details ? details.reason : undefined)

// fo-mobile utils/queue-busy.ts: a busy queue says how many seconds to wait when the server did.
const queueBusyText = (details: unknown) => {
  const sec = retryAfterOf(details)
  if (sec === 0) return ERROR_TEXT[QUEUE_BUSY] ?? COPY.defaultError
  return `${reasonOf(details) === BILLING_LOCKED ? BILLING_PREFIX : BUSY_PREFIX} ${sec}${RETRY_SUFFIX}`
}

export const errorText = (code: string, details?: unknown) =>
  code === STREAM_ERROR.lost ? LOST_TEXT : code === QUEUE_BUSY ? queueBusyText(details) : (ERROR_TEXT[code] ?? COPY.defaultError)

/** fo-mobile formatElapsed: `12초`, `1분 5초`. */
export const elapsedText = (seconds: number) => {
  const min = Math.floor(seconds / SECONDS_PER_MINUTE)
  const sec = seconds % SECONDS_PER_MINUTE
  return min > 0 ? `${min}분 ${sec}초` : `${sec}초`
}

const noticeText = (notice: RunNotice) => (notice.kind === 'failed' ? notice.text : notice.resumable ? COPY.stopResumable : COPY.stopDropped)

/** Where a source opens: its material in the materials stack. */
export const sourcePath = (a: Attachment) => `/materials/${a.kind}/${encodeURIComponent(a.id)}`

const row = (id: string, kind: RowKind, fields: Partial<ChatRow> = {}): ChatRow => ({
  id,
  kind,
  text: '',
  blocks: [],
  sources: [],
  surfaceKind: '',
  url: '',
  marked: { parts: [] },
  live: false,
  card: [],
  undo: '',
  ...fields,
})

const rowOf = (item: ChatItem, ctx: CardContext): ChatRow | null => {
  switch (item.type) {
    case 'user':
      return row(item.id, 'user', { text: item.text })
    case 'agentText':
      return row(item.id, 'bot', {
        text: item.text,
        blocks: splitBotText(item.text),
        sources: (item.sources ?? []).map((s) => ({ key: `${s.kind}-${s.id}`, title: s.title, path: sourcePath(s) })),
        undo: item.undo ?? '',
      })
    case 'notice':
      return row(item.id, 'notice', { text: noticeText(item.notice) })
    case 'tool':
      return item.state === 'err' && item.error ? row(item.id, 'notice', { text: item.error }) : null
    case 'error':
      return row(item.id, 'notice', { text: errorText(item.code, item.details) })
    case 'surface': {
      const messages = JSON.stringify(item.messages)
      return row(item.id, 'surface', { surfaceKind: item.kind, text: messages, card: [cardOf(item.id, item.kind, messages, ctx)] })
    }
    case 'file':
      return row(item.id, 'file', { text: item.name, url: item.url })
    case 'think':
    case 'worked':
      return null
  }
}

export const rowsOf = (items: readonly ChatItem[], ctx: CardContext = STILL): ChatRow[] => items.flatMap((i) => rowOf(i, ctx) ?? [])

const statusOf = (s: ChatState): { status: string; mascot: Mascot } => {
  if (s.run.phase === 'awaiting') return { status: '', mascot: 'help' }
  if (s.run.phase !== 'running') return { status: '', mascot: 'idle' }
  const st = s.run.status
  if (s.run.waitingOn !== null) return { status: st?.text ?? '', mascot: 'help' }
  if (st === null || STORED_THINKING.has(st.text)) return { status: COPY.think, mascot: 'think' }
  if (st.ahead !== null) return { status: st.ahead > 0 ? `${COPY.queue} · 앞에 작업 ${st.ahead}개` : COPY.queue, mascot: 'idle' }
  return { status: st.text.replace(/…$/, ''), mascot: 'work' }
}

const MS_PER_SECOND = 1_000

const elapsedOf = (s: ChatState, now: number) => (s.run.phase === 'running' ? Math.max(0, Math.floor((now - s.run.startedAt) / MS_PER_SECOND)) : -1)

export const threadOf = (s: ChatState, now: number, edits: CardContext['edits'] = STILL.edits): ThreadView => {
  const link = s.link
  const answerable = s.run.phase === 'awaiting' ? (s.run.surfaceId ?? '') : ''
  const newestResult = s.items.filter((x) => x.type === 'surface' && x.kind === 'result').at(-1)?.id ?? ''
  return {
    rows: rowsOf(s.items, { edits, answerable, busy: s.run.phase === 'running', newestResult }),
    running: s.run.phase === 'running',
    ...statusOf(s),
    link: link.phase,
    delayMs: link.phase === 'resume' ? link.delayMs : 0,
    refresh: link.phase === 'resume' && link.refresh,
    elapsed: elapsedOf(s, now),
    answerable,
    newestResult,
  }
}
