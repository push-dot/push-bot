import type { Transcript, Turn } from '../../data/api/contract/bot-contract'
import { isOpenCard } from '../a2ui/answer'
import { surfaceOf } from '../a2ui/view'
import { emptyChat, reduce } from './reducer'
import { CLOSED, IDLE } from './resume'
import type { ChatItem, ChatState, Run, StreamEvent } from './types'

export type Live = Transcript['live']

const asFrame = (turn: Turn, event: Turn['events'][number]) => ({ ...event, turn: turn.id }) as StreamEvent

// A stored turn replays through the same reducer the live stream uses, so a reopened chat draws what the stream showed.
const replay = (s: ChatState, turn: Turn, live: Live): ChatState => {
  const withUser: ChatState = turn.user?.text ? { ...s, items: [...s.items, { type: 'user', id: turn.user.messageId, text: turn.user.text }] } : s
  const events = turn.id === live?.turnId ? turn.events.filter((e) => e.seq <= live.lastSeq) : turn.events
  const opened: ChatState = { ...withUser, link: { phase: 'open', turn: turn.id, seq: null, retries: 0, resend: false } }
  const streamed = events.filter((e) => e.type !== 'status').reduce((acc, e) => reduce(acc, { type: 'frame', event: asFrame(turn, e) }), opened)
  const spoke = streamed.items.slice(withUser.items.length).some((i) => i.type === 'agentText')
  const played: ChatState =
    turn.assistant?.text && !spoke
      ? { ...streamed, items: [...streamed.items, { type: 'agentText', id: `${turn.id}:reply`, text: turn.assistant.text }] }
      : streamed
  if (turn.id === live?.turnId || !turn.assistant || played.link.phase !== 'open') return played
  const last = events.at(-1)
  return reduce(played, {
    type: 'frame',
    event: { type: 'done', operation: null, sources: turn.assistant.sources, seq: (last?.seq ?? 0) + 1, at: last?.at ?? turn.createdAt, turn: turn.id },
  })
}

const isOpen = (item: ChatItem) => {
  if (item.type !== 'surface') return false
  const parsed = surfaceOf({ surfaceId: item.id, kind: item.kind, messages: JSON.stringify(item.messages) })
  return parsed.ok && isOpenCard(parsed.surface)
}

// fo-mobile restoreBotTurns `waiting`: the newest turn, unless it failed or was stopped, still waits on its open card
// (the one its waiting status names, else its last open one), and the server still takes that card's answer.
const waitingRun = (turn: Turn | undefined, items: readonly ChatItem[]): Run => {
  if (!turn || turn.status === 'FAILED' || turn.status === 'CANCELLED') return IDLE
  const cardId = turn.events.flatMap((e) => (e.type === 'status' && e.phase === 'waiting' ? [e.cardId] : [])).at(-1)
  const open = items.filter(isOpen)
  const card = open.find((x) => x.id === cardId) ?? open.at(-1)
  return card ? { phase: 'awaiting', awaiting: null, surfaceId: card.id } : IDLE
}

/** Turns come newest first, as the transcript sends them. The state ends idle or waiting on the newest turn's open
 * card; a live run is followed from `live.lastSeq`. */
export const restoreTurns = (turns: readonly Turn[], live: Live = null): ChatState => {
  const [newest, ...rest] = turns
  const earlier = [...rest].reverse().reduce((acc, turn) => replay(acc, turn, live), emptyChat)
  const s = newest ? replay(earlier, newest, live) : earlier
  return { items: s.items, run: waitingRun(newest, s.items.slice(earlier.items.length)), link: CLOSED }
}

/** The message ids a turn answers to, so a search hit or `?at=` finds the row that holds it. */
export const messageIdsOf = (turn: Turn): string[] => [turn.user?.messageId, turn.assistant?.messageId].filter((id): id is string => typeof id === 'string')
