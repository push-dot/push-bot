import { expect, test } from 'bun:test'
import { emptyChat, reduce } from '../../domain/chat'
import { chatActionOf } from './chat-stream'
import type { ExactStreamEvent } from './exact-stream'

const token = (seq: number, text: string): ExactStreamEvent => ({
  type: 'message',
  data: JSON.stringify({ type: 'token', text, seq, at: '2026-11-25T21:00:00Z', turn: 'job-1' }),
})

test('exactStream events drive the chat reducer through a cut and resume', () => {
  const events: ExactStreamEvent[] = [{ type: 'open', status: 200 }, token(1, '안'), { type: 'error', kind: 'Network', message: 'the event stream ended' }]
  const actions = events.flatMap((e) => chatActionOf(e) ?? [])
  const s = actions.reduce(reduce, reduce(emptyChat, { type: 'send', id: 'u1', text: 'hi', at: 0 }))
  expect(s.link).toEqual({ phase: 'resume', turn: 'job-1', seq: 1, retries: 1, delayMs: 1_000, refresh: false })
})

test('open and unknown frames make no action, broken data and refusals do', () => {
  expect(chatActionOf({ type: 'open', status: 200 })).toBeNull()
  expect(chatActionOf({ type: 'message', data: '{"type":"heartbeat"}' })).toBeNull()
  expect(chatActionOf({ type: 'message', data: '{oops' })).toMatchObject({ type: 'frame', event: { type: 'error', error: { code: 'STREAM_PARSE' } } })
  expect(chatActionOf({ type: 'error', kind: 'Response', status: 401, message: '' })).toEqual({ type: 'closed', reason: { kind: 'unauthorized' } })
})
