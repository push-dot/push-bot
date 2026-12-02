import { REFRESH_RESUME_DELAY_MS, RESUME_DELAYS_MS, STREAM_ERROR } from './constants'
import type { ChatState, CloseReason, Link, Run, ServerError } from './types'

export const CLOSED: Link = { phase: 'closed' }

export const RELOAD: Link = { phase: 'reload' }

export const IDLE: Run = { phase: 'idle', interrupted: false }

const LOST: ServerError = { code: STREAM_ERROR.lost, message: 'stream closed and could not be resumed' }

const UNAUTHORIZED: ServerError = { code: STREAM_ERROR.unauthorized, message: 'stream closed before the session was renewed' }

export const fail = (s: ChatState, error: ServerError): ChatState => ({
  items: [...s.items, { type: 'error', id: `err-${s.items.length}`, ...error }],
  run: IDLE,
  link: CLOSED,
})

export const closeLink = (s: ChatState, reason: CloseReason): ChatState => {
  const { link } = s
  if (link.phase === 'closed' || link.phase === 'reload') return s
  if (reason.kind === 'idle') return { ...s, run: s.run.phase === 'running' ? IDLE : s.run, link: RELOAD }
  if (reason.kind === 'rejected') return fail(s, reason.error)
  const refresh = reason.kind === 'unauthorized'
  if (link.seq === null) return fail(s, refresh ? UNAUTHORIZED : LOST)
  const delayMs = refresh ? REFRESH_RESUME_DELAY_MS : RESUME_DELAYS_MS[link.retries]
  if (delayMs === undefined || link.retries >= RESUME_DELAYS_MS.length) return fail(s, LOST)
  return { ...s, link: { phase: 'resume', turn: link.turn, seq: link.seq, retries: link.retries + 1, delayMs, refresh } }
}
