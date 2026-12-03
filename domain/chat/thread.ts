import { type ModelEdit, type SurfaceView, surfaceView } from '../a2ui/view'
import { displayName } from '../docs'
import { UPLOAD_COPY } from '../files'
import { keepHangulWords } from '../text'
import { type Block, keepBlockWords, type Line, plainLine, plainOf, splitBotText } from './bot-text'
import { MS_PER_SECOND, STREAM_ERROR, UPLOAD_ERROR } from './constants'
import type { Attachment, Awaiting, ChatItem, ChatState, RunNotice } from './types'

// The view's picture of a chat: one row shape for every kind, so a Contract `for` draws the thread from one list.

export type RowKind = 'user' | 'bot' | 'notice' | 'readOff' | 'surface' | 'file' | 'queued'

export type SourceLink = { key: string; title: string; path: string }

export type ChatRow = {
  id: string
  kind: RowKind
  text: string
  blocks: Block[]
  sources: SourceLink[]
  surfaceKind: string
  url: string
  /**
   * A plain-text row's text as drawn (user, notice, read-off, queued): Korean words kept whole, and in a search cut into
   * plain and find-hit parts (domain/chat/marks.ts). `text` stays as written, for the accessibility label and comparisons.
   */
  marked: Line
  /** A row that came in after the chat opened: it plays the appear animation (fo-mobile Appear). */
  live: boolean
  /** A Bot card's view model (components/a2ui), one element for a surface row, none for any other. */
  card: SurfaceView[]
  /** A profile change this bot line can put back (`PROFILE_UPDATE_TOOL`). */
  undo: string
  /**
   * A name as fo-mobile shows it, without its extension (displayName): a file card's file, a user message's attachment
   * chip. A bot answer's words without Markdown marks (plainOf), which VoiceOver reads for the bubble.
   */
  label: string
}

/** What a card's view depends on beyond its messages: the run, and what the person picked or typed in it. */
export type CardContext = { edits: ReadonlyMap<string, readonly ModelEdit[]>; answerable: string; busy: boolean; newestResult: string }

const STILL: CardContext = { edits: new Map(), answerable: '', busy: false, newestResult: '' }

// As BLOCKS below for answers: every stream frame draws every card again, yet a card changes only when its messages, its
// edits or the run around it do. A card keeps its view until one of those changes, so a frame parses no card it did not touch.
const CARDS_KEPT = 500
const CARDS = new Map<string, { key: string; view: SurfaceView }>()
const cardOf = (surfaceId: string, kind: string, messages: string, ctx: CardContext) => {
  const input = {
    surfaceId,
    kind,
    messages,
    edits: ctx.edits.get(surfaceId) ?? [],
    interactive: ctx.answerable === surfaceId,
    busy: ctx.busy,
    newestResult: ctx.newestResult,
  }
  const key = JSON.stringify(input)
  const hit = CARDS.get(surfaceId)
  CARDS.delete(surfaceId)
  const entry = hit?.key === key ? hit : { key, view: surfaceView(input) }
  CARDS.set(surfaceId, entry)
  if (CARDS.size > CARDS_KEPT) CARDS.delete(CARDS.keys().next().value as string)
  return entry.view
}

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
  /** The run ended on a card the person must answer (fo-mobile `awaiting`): the status line asks for it. */
  awaiting: boolean
  /** The newest message was refused for spent credits (fo-mobile useChatLimit `refused`). */
  creditsOut: boolean
  /** The newest turn failed, or the run waits on the person: the header lamp goes red (fo-mobile turnFailed, `attention`). */
  failed: boolean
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

// fo-mobile USAGE_EXHAUSTED_CODES: the credit banner says it, so the thread draws no line for them (entries.ts errorView).
const USAGE_EXHAUSTED = new Set(['FEATURE_DISABLED', 'INSUFFICIENT_CREDITS'])

export const READ_OFF_CODE = 'FILES_READ_OFF'

// fo-mobile READ_OFF_TEXT: the line over 서류 첨부 and 설정 열기.
export const READ_OFF_TEXT = '내 자료 읽기가 꺼져 있어서 마이 › 서류와 북마크 공고를 읽을 수 없어요. 서류를 직접 첨부하거나, 설정에서 내 자료 읽기를 켜 주세요.'

/** fo-mobile AWAITING_TEXT: the status line while a card waits on the person. */
export const AWAITING_TEXT: Record<Awaiting, string> = { approval: '확인을 기다리고 있어요', choice: '답을 기다리고 있어요' }

const ERROR_TEXT: Record<string, string> = {
  FEATURE_DISABLED: USAGE_BODY,
  INSUFFICIENT_CREDITS: USAGE_BODY,
  PLAN_REQUIRED: '플랜을 올리면 쓸 수 있어요.',
  QUEUE_BUSY: '지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.',
  APPROVAL_ALREADY_RESOLVED: '이미 답한 요청이에요.',
  APPROVAL_EXPIRED: '시간이 지나서 답할 수 없어요. 다시 보내 주세요.',
  NOT_CONFIGURED: '지금은 Bot을 쓸 수 없어요. 잠시 뒤에 다시 해 주세요.',
  [READ_OFF_CODE]: READ_OFF_TEXT,
  // fo-mobile UPLOAD_ERROR_TEXT, and its words for a file push-be refuses or finds too large.
  [UPLOAD_ERROR.failed]: `${UPLOAD_COPY.failed.title}. ${UPLOAD_COPY.failed.body}`,
  [UPLOAD_ERROR.rejected]: `${UPLOAD_COPY.rejected.title}. ${UPLOAD_COPY.rejected.chat}`,
  [UPLOAD_ERROR.tooBig]: `${UPLOAD_COPY.tooBig.title}. ${UPLOAD_COPY.tooBig.body}`,
  [UPLOAD_ERROR.quota]: `${UPLOAD_COPY.quota.title}. ${UPLOAD_COPY.quota.body}`,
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
  label: '',
  ...fields,
})

// Every stream frame draws the whole thread again, yet only the answer being streamed changes: an answer's blocks
// are kept by its text, so a frame parses and joins one answer, not every one (about 2.5 ms per 100 answers on a Mac).
// One entry per answer, holding its latest text only, so a streamed answer replaces its own entry frame by frame
// instead of keeping every prefix; the 500 most recently drawn answers stay.
const ANSWERS_KEPT = 500
const BLOCKS = new Map<string, { text: string; blocks: Block[]; plain: string }>()
const readAnswer = (text: string) => {
  const blocks = splitBotText(text)
  return { text, blocks: blocks.map(keepBlockWords), plain: plainOf(blocks) }
}
const drawnAnswer = (id: string, text: string) => {
  const hit = BLOCKS.get(id)
  BLOCKS.delete(id)
  const entry = hit?.text === text ? hit : readAnswer(text)
  BLOCKS.set(id, entry)
  if (BLOCKS.size > ANSWERS_KEPT) BLOCKS.delete(BLOCKS.keys().next().value as string)
  return entry
}

/** A row of plain text: `text` as written (read aloud, compared), `marked` as drawn. */
export const textRow = (id: string, kind: RowKind, text: string): ChatRow => row(id, kind, { text, marked: plainLine(text) })

const rowOf = (item: ChatItem, ctx: CardContext): ChatRow | null => {
  switch (item.type) {
    case 'user':
      return row(item.id, 'user', { text: item.text, marked: plainLine(item.text), label: (item.chips ?? []).map(displayName).join(', ') })
    case 'agentText': {
      const drawn = drawnAnswer(item.id, item.text)
      return row(item.id, 'bot', {
        text: item.text,
        blocks: drawn.blocks,
        label: drawn.plain,
        sources: (item.sources ?? []).map((s) => ({ key: `${s.kind}-${s.id}`, title: keepHangulWords(displayName(s.title)), path: sourcePath(s) })),
        undo: item.undo ?? '',
      })
    }
    case 'notice':
      return textRow(item.id, 'notice', noticeText(item.notice))
    case 'tool':
      return item.state === 'err' && item.error ? textRow(item.id, 'notice', item.error) : null
    case 'error':
      if (USAGE_EXHAUSTED.has(item.code)) return null
      if (item.code === READ_OFF_CODE) return textRow(item.id, 'readOff', READ_OFF_TEXT)
      return textRow(item.id, 'notice', errorText(item.code, item.details))
    case 'surface': {
      const messages = JSON.stringify(item.messages)
      return row(item.id, 'surface', { surfaceKind: item.kind, text: messages, card: [cardOf(item.id, item.kind, messages, ctx)] })
    }
    case 'file':
      return row(item.id, 'file', { text: item.name, url: item.url, label: displayName(item.name) })
    case 'think':
    case 'worked':
      return null
  }
}

export const rowsOf = (items: readonly ChatItem[], ctx: CardContext = STILL): ChatRow[] => items.flatMap((i) => rowOf(i, ctx) ?? [])

const statusOf = (s: ChatState): { status: string; mascot: Mascot } => {
  if (s.run.phase === 'awaiting') return s.run.awaiting ? { status: AWAITING_TEXT[s.run.awaiting], mascot: 'help' } : { status: '', mascot: 'idle' }
  if (s.run.phase !== 'running') return { status: '', mascot: 'idle' }
  const st = s.run.status
  if (s.run.waitingOn !== null) return { status: st?.text ?? '', mascot: 'help' }
  if (st === null || STORED_THINKING.has(st.text)) return { status: COPY.think, mascot: 'think' }
  if (st.ahead !== null) return { status: st.ahead > 0 ? `${COPY.queue} · 앞에 작업 ${st.ahead}개` : COPY.queue, mascot: 'idle' }
  return { status: st.text.replace(/…$/, ''), mascot: 'work' }
}

// A waiting card counts from when the line shows (fo-mobile AwaitingRow `since`), so its base stays 0.
const elapsedOf = (s: ChatState, now: number) =>
  s.run.phase === 'running' ? Math.max(0, Math.floor((now - s.run.startedAt) / MS_PER_SECOND)) : s.run.phase === 'awaiting' && s.run.awaiting ? 0 : -1

const UNCOUNTED_ERRORS = new Set<string>([...Object.values(UPLOAD_ERROR), QUEUE_BUSY])

const failedItem = (item: ChatItem) =>
  item.type === 'error'
    ? !UNCOUNTED_ERRORS.has(item.code)
    : item.type === 'tool'
      ? item.state === 'err' && !!item.error
      : item.type === 'notice' && item.notice.kind !== 'stopped'

/** fo-mobile turnFailed: something after the person's last message went wrong. */
export const turnFailed = (items: readonly ChatItem[]) => items.slice(items.map((item) => item.type).lastIndexOf('user') + 1).some(failedItem)

const creditsRefused = (items: readonly ChatItem[]) => {
  const last = items.at(-1)
  return last?.type === 'error' && USAGE_EXHAUSTED.has(last.code)
}

/** `queued`: messages wait to go after this run; a card's own send waits too (fo-mobile runSurfaceAction `busy`). */
export const threadOf = (s: ChatState, now: number, edits: CardContext['edits'] = STILL.edits, queued = false): ThreadView => {
  const link = s.link
  const answerable = s.run.phase === 'awaiting' ? (s.run.surfaceId ?? '') : ''
  const newestResult = s.items.filter((x) => x.type === 'surface' && x.kind === 'result').at(-1)?.id ?? ''
  return {
    rows: rowsOf(s.items, { edits, answerable, busy: s.run.phase === 'running' || queued, newestResult }),
    running: s.run.phase === 'running',
    ...statusOf(s),
    link: link.phase,
    delayMs: link.phase === 'resume' ? link.delayMs : 0,
    refresh: link.phase === 'resume' && link.refresh,
    elapsed: elapsedOf(s, now),
    answerable,
    newestResult,
    awaiting: s.run.phase === 'awaiting' && s.run.awaiting !== null,
    creditsOut: creditsRefused(s.items),
    // fo-mobile `waiting`: the card a run waits on, kept when it ends on that card.
    failed: turnFailed(s.items) || (s.run.phase === 'running' && s.run.waitingOn !== null) || (s.run.phase === 'awaiting' && s.run.surfaceId !== null),
  }
}
