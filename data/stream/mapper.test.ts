import { describe, expect, test } from 'bun:test'
import type { StreamFrame } from '../../domain/stream'
import { createStreamMapper } from './mapper'

type Frame = StreamFrame & { text?: string }

const fold = (text: string, frame: Frame) => (frame.type === 'token' ? text + (frame.text ?? '') : text)
const message = (frame: object) => ({ type: 'message', data: JSON.stringify(frame) })
const ended = { type: 'error', kind: 'Network', message: 'the event stream ended' }

describe('exactStream mapper', () => {
  test('folds each frame into state and tracks the seq to resume after', () => {
    const map = createStreamMapper<string, Frame>({ initial: '', fold })
    map(message({ type: 'token', text: 'he', seq: 1 }))
    const snapshot = map(message({ type: 'token', text: 'llo', seq: 2 }))
    expect(snapshot).toEqual({ state: 'hello', cursor: { lastSeq: 2, terminal: null }, next: null })
  })

  test('the end after done finishes; an end without it resumes from the last seq', () => {
    const finished = createStreamMapper<string, Frame>({ initial: '', fold })
    finished(message({ type: 'done', seq: 3, operation: null }))
    expect(finished(ended).next).toEqual({ kind: 'finished', reason: 'terminal' })

    const cut = createStreamMapper<string, Frame>({ initial: '', fold, after: 9 })
    cut(message({ type: 'token', text: 'x', seq: 10 }))
    expect(cut(ended).next).toEqual({ kind: 'resume', after: 10, delayMs: 1_000 })
  })

  test('a 401 before any frame asks for a refresh, then a follow from where it was', () => {
    const map = createStreamMapper<string, Frame>({ initial: '', fold, after: 4 })
    expect(map({ type: 'error', kind: 'Response', status: 401, message: '' }).next).toEqual({ kind: 'refreshThenResume', after: 4 })
  })

  test('an unreadable frame ends the stream as an error, like push-fe', () => {
    const map = createStreamMapper<string, Frame>({ initial: '', fold })
    map({ type: 'message', data: '{oops' })
    expect(map(ended)).toEqual({ state: '', cursor: { lastSeq: null, terminal: 'error' }, next: { kind: 'finished', reason: 'terminal' } })
  })

  test('nothing after the end changes the snapshot', () => {
    const map = createStreamMapper<string, Frame>({ initial: '', fold })
    const end = map(ended)
    expect(map(message({ type: 'token', text: 'late', seq: 1 }))).toBe(end)
  })
})
