import { withModel } from '../a2ui/answer'
import { MS_PER_SECOND } from './constants'
import { CLOSED, closeLink, IDLE } from './resume'
import type { ChatAction, ChatItem, ChatState, Link, Run, StreamEvent } from './types'

type Frame<T extends StreamEvent['type']> = Extract<StreamEvent, { type: T }>
type Running = Extract<Run, { phase: 'running' }>
type OpenLink = Extract<Link, { phase: 'open' | 'resume' }>
type SurfaceItem = Extract<ChatItem, { type: 'surface' }>

export const emptyChat: ChatState = { items: [], run: IDLE, link: CLOSED }

const TERMINAL: ReadonlySet<StreamEvent['type']> = new Set(['done', 'error', 'cancelled'])

const openLink = (turn: string | null, seq: number | null, retries = 0, resend = false): Link => ({ phase: 'open', turn, seq, retries, resend })

const isFresh = (link: OpenLink, ev: StreamEvent) => {
  if (ev.seq === undefined || ev.turn !== link.turn || link.seq === null) return true
  return ev.seq > link.seq
}

const lastIndex = (items: ChatItem[], match: (item: ChatItem) => boolean) => {
  for (let i = items.length - 1; i >= 0; i -= 1) {
    const item = items[i]
    if (item && match(item)) return i
  }
  return -1
}

const lastItem = (items: ChatItem[]): ChatItem | undefined => items[items.length - 1]

const replaceAt = (items: ChatItem[], i: number, item: ChatItem) => items.map((x, j) => (j === i ? item : x))

const mergeSurface = (current: SurfaceItem, next: SurfaceItem): SurfaceItem => ({
  ...current,
  kind: next.kind,
  messages: [...current.messages, ...next.messages.filter((m) => !(typeof m === 'object' && m !== null && 'createSurface' in m))],
})

const upsert = (items: ChatItem[], item: ChatItem) => {
  const i = items.findIndex((x) => x.id === item.id)
  if (i < 0) return [...items, item]
  const current = items[i]
  return replaceAt(items, i, current?.type === 'surface' && item.type === 'surface' ? mergeSurface(current, item) : item)
}

const running = (s: ChatState, startedAt: number): Running =>
  s.run.phase === 'running' ? s.run : { phase: 'running', startedAt, status: null, waitingOn: null, after: lastItem(s.items)?.id ?? null }

const withItems = (s: ChatState, items: ChatItem[], at: string): ChatState => ({ ...s, items, run: running(s, Date.parse(at)) })

const token = (s: ChatState, ev: Frame<'token'>): ChatState => {
  const last = lastItem(s.items)
  const items =
    last?.type === 'agentText' && !last.undo
      ? replaceAt(s.items, s.items.length - 1, { ...last, text: last.text + ev.text })
      : [...s.items, { type: 'agentText' as const, id: `${ev.turn}:${ev.seq}`, text: ev.text }]
  return withItems(s, items, ev.at)
}

const status = (s: ChatState, ev: Frame<'status'>): ChatState => {
  const current = running(s, Date.parse(ev.since))
  return {
    ...s,
    run: {
      ...current,
      startedAt: ev.phase === 'waiting' ? current.startedAt : Date.parse(ev.since),
      status: { text: ev.text, ahead: ev.phase === 'queued' ? ev.ahead : null },
      waitingOn: ev.phase === 'waiting' ? ev.cardId : null,
    },
  }
}

// fo-mobile PROFILE_UPDATE_TOOL: the run changed the profile at once, and the chat offers to put it back.
export const PROFILE_UPDATE_TOOL = 'update_my_profile'
export const PROFILE_SAVED = '프로필을 고쳤어요.'

const profileChangeOf = (ev: Frame<'tool'>) =>
  ev.name === PROFILE_UPDATE_TOOL && ev.state === 'ok' && typeof ev.result?.changeId === 'string' ? ev.result.changeId : undefined

const tool = (s: ChatState, ev: Frame<'tool'>): ChatState => {
  const open = lastIndex(s.items, (x) => x.type === 'tool' && x.name === ev.name && (x.state === 'run' || x.state === 'wait'))
  const error = ev.state === 'err' && typeof ev.result?.error === 'string' ? ev.result.error : undefined
  const item: ChatItem = {
    type: 'tool',
    id: s.items[open]?.id ?? `tool-${ev.turn}:${ev.seq}`,
    name: ev.name,
    action: ev.summary,
    state: ev.state,
    ...(ev.target ? { target: ev.target } : {}),
    ...(ev.resultLine ? { result: ev.resultLine } : {}),
    ...(ev.extra?.length ? { extra: ev.extra } : {}),
    ...(ev.warning ? { warning: ev.warning } : {}),
    ...(error ? { error } : {}),
  }
  const items = open < 0 ? [...s.items, item] : replaceAt(s.items, open, item)
  const change = profileChangeOf(ev)
  return withItems(s, change ? upsert(items, { type: 'agentText', id: `undo-${change}`, text: PROFILE_SAVED, undo: change }) : items, ev.at)
}

const stop = (s: ChatState, resumable: boolean, turn: string | undefined): ChatState => {
  const last = lastItem(s.items)
  const items = last?.type === 'notice' && last.notice.kind === 'stopped' ? s.items.slice(0, -1) : s.items
  return {
    items: upsert(items, { type: 'notice', id: `stopped-${turn ?? items.length}`, notice: { kind: 'stopped', resumable } }),
    run: { phase: 'idle', interrupted: true },
    link: CLOSED,
  }
}

const lastSurfaceId = (s: ChatState, after: string | null) => {
  const from = after === null ? 0 : s.items.findIndex((x) => x.id === after) + 1
  const at = lastIndex(s.items, (x) => x.type === 'surface')
  return at >= from ? (s.items[at]?.id ?? null) : null
}

const withSources = (items: ChatItem[], ev: Frame<'done'>) => {
  const at = lastIndex(items, (x) => x.type === 'agentText' || x.type === 'user')
  const line = items[at]
  return ev.sources?.length && line?.type === 'agentText' ? replaceAt(items, at, { ...line, sources: ev.sources }) : items
}

const done = (s: ChatState, ev: Frame<'done'>): ChatState => {
  const run = s.run.phase === 'running' ? s.run : null
  const seconds = run ? Math.max(1, Math.round((Date.parse(ev.at) - run.startedAt) / MS_PER_SECOND)) : 0
  const items = withSources(s.items, ev)
  return {
    ...s,
    items: [...items, { type: 'worked', id: `worked-${ev.turn}`, seconds }],
    run: ev.awaiting ? { phase: 'awaiting', awaiting: ev.awaiting, surfaceId: run?.waitingOn ?? lastSurfaceId(s, run?.after ?? null) } : IDLE,
  }
}

const applyEvent = (s: ChatState, ev: StreamEvent): ChatState => {
  switch (ev.type) {
    case 'token':
      return token(s, ev)
    case 'status':
      return status(s, ev)
    case 'tool':
      return tool(s, ev)
    case 'a2ui':
      return withItems(s, upsert(s.items, { type: 'surface', id: ev.surfaceId, kind: ev.kind, messages: ev.messages }), ev.at)
    case 'think':
      return withItems(s, upsert(s.items, { type: 'think', id: `think-${ev.turn}:${ev.seq}`, seconds: ev.seconds }), ev.at)
    case 'file':
      return withItems(s, upsert(s.items, { type: 'file', id: `file-${ev.fileId}`, name: ev.name, url: ev.downloadUrl }), ev.at)
    case 'notice':
      return ev.text ? withItems(s, [...s.items, { type: 'notice', id: `notice-${ev.turn}:${ev.seq}`, notice: { kind: 'failed', text: ev.text } }], ev.at) : s
    case 'cancelled':
      return stop(s, ev.resumable === true, ev.turn)
    case 'done':
      return done(s, ev)
    case 'error':
      return { ...s, run: IDLE, items: upsert(s.items, { type: 'error', id: `err-${ev.turn ?? ''}:${ev.seq ?? s.items.length}`, ...ev.error }) }
  }
}

const frame = (s: ChatState, ev: StreamEvent): ChatState => {
  const { link } = s
  if (link.phase === 'closed' || link.phase === 'reload' || link.phase === 'resend' || !isFresh(link, ev)) return s
  return { ...applyEvent(s, ev), link: TERMINAL.has(ev.type) ? CLOSED : openLink(ev.turn ?? link.turn, ev.seq ?? link.seq) }
}

const patchModel = (items: ChatItem[], surfaceId: string, values: Record<string, unknown>): ChatItem[] =>
  items.map((x) => (x.type === 'surface' && x.id === surfaceId ? { ...x, messages: withModel(x.messages, surfaceId, values) } : x))

const awaitingOf = (items: ChatItem[], surfaceId: string) =>
  items.find((x) => x.id === surfaceId && x.type === 'surface' && x.kind === 'choice') ? 'choice' : 'approval'

export const reduce = (s: ChatState, action: ChatAction): ChatState => {
  switch (action.type) {
    case 'send':
      return {
        items: [...s.items, { type: 'user', id: action.id, text: action.text, ...(action.chips?.length ? { chips: action.chips } : {}) }],
        run: { phase: 'running', startedAt: action.at, status: null, waitingOn: null, after: action.id },
        link: openLink(null, null, 0, true),
      }
    // The send went out again with the renewed token: a second 401 ends it.
    case 'resent':
      return { ...s, link: openLink(null, null) }
    case 'follow':
      return {
        ...s,
        run: running(s, action.at),
        link: openLink(action.turn, action.after, s.link.phase === 'resume' ? s.link.retries : 0, action.send === true),
      }
    case 'frame':
      return frame(s, action.event)
    case 'closed':
      return closeLink(s, action.reason)
    case 'stopped':
      return stop(s, action.resumable, undefined)
    // A send the server refused until the person agrees (fo-mobile clearWorking): the run stops without a notice.
    case 'paused':
      return { ...s, run: IDLE, link: CLOSED }
    // fo-mobile answerSurface: the card closes and the run works while the answer is posted.
    case 'answer':
      return {
        ...s,
        items: patchModel(s.items, action.surfaceId, { open: false, picked: action.picked }),
        run: { phase: 'running', startedAt: action.at, status: null, waitingOn: null, after: action.surfaceId },
      }
    // The server took the answer without resuming (200): nothing runs.
    case 'answerDone':
      return { ...s, run: IDLE }
    // fo-mobile reopen and failWith: the card asks again and the error shows as an error item.
    case 'reopen':
      return {
        ...s,
        items: [...patchModel(s.items, action.surfaceId, { open: true, picked: [] }), { type: 'error', id: `err-answer-${s.items.length}`, ...action.error }],
        run: { phase: 'awaiting', awaiting: awaitingOf(s.items, action.surfaceId), surfaceId: action.surfaceId },
      }
    case 'sources': {
      const at = lastIndex(s.items, (x) => x.type === 'agentText' && x.id.startsWith(`${action.turn}:`))
      const line = s.items[at]
      return line?.type === 'agentText' && action.sources.length ? { ...s, items: replaceAt(s.items, at, { ...line, sources: action.sources }) } : s
    }
  }
}
