import { expect, test } from 'bun:test'
import { parseData } from '../domain/chat'
import { ANSWER, turnFrames } from './gate/stream-proxy'

test('the gate proxy frames a turn as push-be does: the chat parser reads every frame and the tokens join back to the answer', () => {
  const frames = turnFrames('t1', ANSWER, 3)
  const events = frames.map((f) => parseData(JSON.stringify(f)))
  expect(events.map((e) => e?.type)).toEqual(['status', 'status', ...Array(Math.ceil(ANSWER.length / 3)).fill('token'), 'done'])
  expect(events.flatMap((e) => (e?.type === 'token' ? [e.text] : [])).join('')).toBe(ANSWER)
  expect(frames.map((f) => f.seq)).toEqual(frames.map((_, i) => 1000 + i))
})
