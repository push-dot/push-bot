import { expect, test } from 'bun:test'
import { signalOf } from './exact-stream'

test('exactStream events become open, data and close signals for the chat domain', () => {
  expect(signalOf({ type: 'open', status: 200 })).toEqual({ type: 'open' })
  expect(signalOf({ type: 'message', data: '{"type":"token"}' })).toEqual({ type: 'data', data: '{"type":"token"}' })
  expect(signalOf({ type: 'done', data: new TextEncoder().encode('{}').buffer })).toEqual({ type: 'data', data: '{}' })
  expect(signalOf({ type: 'error', kind: 'Network', message: 'the event stream ended' })).toEqual({ type: 'close', reason: { kind: 'ended' } })
  expect(signalOf({ type: 'error', kind: 'Response', status: 204, message: '' })).toEqual({ type: 'close', reason: { kind: 'idle' } })
  expect(signalOf({ type: 'error', kind: 'Response', status: 401, message: '' })).toEqual({ type: 'close', reason: { kind: 'unauthorized' } })
  expect(signalOf({ type: 'error', kind: 'Response', status: 404, message: 'gone' })).toEqual({
    type: 'close',
    reason: { kind: 'rejected', error: { code: 'HTTP_404', message: 'gone' } },
  })
  expect(signalOf({ type: 'error', kind: 'Refused', message: 'outside the grants' })).toEqual({
    type: 'close',
    reason: { kind: 'rejected', error: { code: 'REFUSED', message: 'outside the grants' } },
  })
})
