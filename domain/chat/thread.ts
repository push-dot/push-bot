import { type Block, splitBotText } from './bot-text'
import { STREAM_ERROR } from './constants'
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
}

export const COPY = {
  think: '생각 중',
  queue: '순서를 기다리는 중',
  stopResumable: '작업을 중지했어요. 어떻게 할지 알려 주세요.',
  stopDropped: '중지했어요. 고치던 내용은 반영하지 않았어요.',
  defaultError: '작업을 이어가지 못했어요. 다시 보내 주세요.',
} as const

const USAGE_BODY = '이번 달 사용량을 모두 썼어요.'

const ERROR_TEXT: Record<string, string> = {
  FEATURE_DISABLED: USAGE_BODY,
  INSUFFICIENT_CREDITS: USAGE_BODY,
  PLAN_REQUIRED: '플랜을 올리면 쓸 수 있어요.',
  QUEUE_BUSY: '지금 요청이 많아요. 잠시 뒤에 다시 보내 주세요.',
  APPROVAL_ALREADY_RESOLVED: '이미 답한 요청이에요.',
  APPROVAL_EXPIRED: '시간이 지나서 답할 수 없어요. 다시 보내 주세요.',
  NOT_CONFIGURED: '지금은 Bot을 쓸 수 없어요. 잠시 뒤에 다시 해 주세요.',
}

const STORED_THINKING = new Set(['생각 중', '생각하는 중…'])

// fo-mobile adds DISCONNECT_REASON to a run the stream lost, as an error notice.
const LOST_TEXT = '작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?'

export const errorText = (code: string) => (code === STREAM_ERROR.lost ? LOST_TEXT : (ERROR_TEXT[code] ?? COPY.defaultError))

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
  ...fields,
})

const rowOf = (item: ChatItem): ChatRow | null => {
  switch (item.type) {
    case 'user':
      return row(item.id, 'user', { text: item.text })
    case 'agentText':
      return row(item.id, 'bot', {
        text: item.text,
        blocks: splitBotText(item.text),
        sources: (item.sources ?? []).map((s) => ({ key: `${s.kind}-${s.id}`, title: s.title, path: sourcePath(s) })),
      })
    case 'notice':
      return row(item.id, 'notice', { text: noticeText(item.notice) })
    case 'tool':
      return item.state === 'err' && item.error ? row(item.id, 'notice', { text: item.error }) : null
    case 'error':
      return row(item.id, 'notice', { text: errorText(item.code) })
    case 'surface':
      return row(item.id, 'surface', { surfaceKind: item.kind, text: JSON.stringify(item.messages) })
    case 'file':
      return row(item.id, 'file', { text: item.name, url: item.url })
    case 'think':
    case 'worked':
      return null
  }
}

export const rowsOf = (items: readonly ChatItem[]): ChatRow[] => items.flatMap((i) => rowOf(i) ?? [])

const statusOf = (s: ChatState): { status: string; mascot: Mascot } => {
  if (s.run.phase === 'awaiting') return { status: '', mascot: 'help' }
  if (s.run.phase !== 'running') return { status: '', mascot: 'idle' }
  const st = s.run.status
  if (s.run.waitingOn !== null) return { status: st?.text ?? '', mascot: 'help' }
  if (st === null || STORED_THINKING.has(st.text)) return { status: COPY.think, mascot: 'think' }
  if (st.ahead !== null) return { status: st.ahead > 0 ? `${COPY.queue} · 앞에 작업 ${st.ahead}개` : COPY.queue, mascot: 'idle' }
  return { status: st.text.replace(/…$/, ''), mascot: 'work' }
}

export const threadOf = (s: ChatState): ThreadView => {
  const link = s.link
  return {
    rows: rowsOf(s.items),
    running: s.run.phase === 'running',
    ...statusOf(s),
    link: link.phase,
    delayMs: link.phase === 'resume' ? link.delayMs : 0,
    refresh: link.phase === 'resume' && link.refresh,
  }
}
