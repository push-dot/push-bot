import type { Transcript, Turn } from '../../data/api/contract/bot-contract'
import { emptyChat, reduce } from './reducer'
import { CLOSED, IDLE } from './resume'
import type { ChatState, StreamEvent } from './types'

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

/** Turns come newest first, as the transcript sends them. The state ends idle; a live run is followed from `live.lastSeq`. */
export const restoreTurns = (turns: readonly Turn[], live: Live = null): ChatState => {
  const s = [...turns].reverse().reduce((acc, turn) => replay(acc, turn, live), emptyChat)
  return { items: s.items, run: IDLE, link: CLOSED }
}

/** The message ids a turn answers to, so a search hit or `?at=` finds the row that holds it. */
export const messageIdsOf = (turn: Turn): string[] => [turn.user?.messageId, turn.assistant?.messageId].filter((id): id is string => typeof id === 'string')
