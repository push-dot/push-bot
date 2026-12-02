import { describe, expect, test } from 'bun:test'
import { advance, FRESH_BUDGET, nextStep, type StreamClosure, spend, startCursor } from './stream'

const network: StreamClosure = { kind: 'Network', message: 'the event stream ended' }
const response = (status: number): StreamClosure => ({ kind: 'Response', message: '', status })

describe('stream cursor', () => {
  test('keeps the last seq and remembers a terminal event', () => {
    let cursor = startCursor(4)
    cursor = advance(cursor, { type: 'token', seq: 5 })
    cursor = advance(cursor, { type: 'status' })
    expect(cursor).toEqual({ lastSeq: 5, terminal: null })
    expect(advance(cursor, { type: 'done', seq: 6 })).toEqual({ lastSeq: 6, terminal: 'done' })
  })
})

describe('what to do when a stream closes', () => {
  const live = advance(startCursor(), { type: 'token', seq: 7 })

  test('a close after done, cancelled or error is the normal end', () => {
    for (const type of ['done', 'cancelled', 'error']) {
      expect(nextStep(advance(live, { type, seq: 8 }), network, FRESH_BUDGET)).toEqual({ kind: 'finished', reason: 'terminal' })
    }
  })

  test('a cut stream resumes after the last seq, backing off 1s, 2s, 4s, then fails', () => {
    let budget = FRESH_BUDGET
    const delays: number[] = []
    for (;;) {
      const step = nextStep(live, network, budget)
      if (step.kind !== 'resume') {
        expect(step).toEqual({ kind: 'failed', closure: network })
        break
      }
      expect(step.after).toBe(7)
      delays.push(step.delayMs)
      budget = spend(budget, step)
    }
    expect(delays).toEqual([1_000, 2_000, 4_000])
  })

  test('204 from follow means nothing runs', () => {
    expect(nextStep(live, response(204), FRESH_BUDGET)).toEqual({ kind: 'finished', reason: 'idle' })
  })

  test('401 refreshes once and resumes by following, never by sending again', () => {
    const first = nextStep(live, response(401), FRESH_BUDGET)
    expect(first).toEqual({ kind: 'refreshThenResume', after: 7 })
    expect(nextStep(live, response(401), spend(FRESH_BUDGET, first))).toEqual({ kind: 'failed', closure: response(401) })
  })

  test('5xx resumes, other 4xx and refused grants fail, an abort just stops', () => {
    expect(nextStep(live, response(503), FRESH_BUDGET).kind).toBe('resume')
    expect(nextStep(live, response(404), FRESH_BUDGET).kind).toBe('failed')
    expect(nextStep(live, { kind: 'Refused', message: 'outside the grants' }, FRESH_BUDGET).kind).toBe('failed')
    expect(nextStep(live, { kind: 'Aborted', message: '' }, FRESH_BUDGET)).toEqual({ kind: 'finished', reason: 'aborted' })
  })
})
