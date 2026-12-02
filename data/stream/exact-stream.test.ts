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

test('a refused reply keeps push-be error code and details, with Retry-After standing in for a missing wait', () => {
  const body = (code: string, details?: unknown) => JSON.stringify({ error: { code, message: 'm', details } })
  expect(signalOf({ type: 'error', kind: 'Response', status: 403, message: 'HTTP 403', data: body('CONSENT_REQUIRED') })).toEqual({
    type: 'close',
    reason: { kind: 'rejected', error: { code: 'CONSENT_REQUIRED', message: 'm', details: {} } },
  })
  const retry = { get: (name: string) => (name === 'Retry-After' ? '12' : null) }
  expect(
    signalOf({ type: 'error', kind: 'Response', status: 429, message: 'HTTP 429', data: body('QUEUE_BUSY', { reason: 'BILLING_LOCKED' }), headers: retry }),
  ).toEqual({
    type: 'close',
    reason: { kind: 'rejected', error: { code: 'QUEUE_BUSY', message: 'm', details: { reason: 'BILLING_LOCKED', retryAfterSec: 12 } } },
  })
  expect(
    signalOf({
      type: 'error',
      kind: 'Response',
      status: 429,
      message: 'HTTP 429',
      data: body('QUEUE_BUSY', { retryAfterSec: 3 }),
      headers: { 'retry-after': '12' },
    }),
  ).toMatchObject({
    reason: { error: { details: { retryAfterSec: 3 } } },
  })
  expect(
    signalOf({ type: 'error', kind: 'Response', status: 429, message: 'HTTP 429', data: body('QUEUE_BUSY'), headers: { 'Retry-After': '7' } }),
  ).toMatchObject({
    reason: { error: { details: { retryAfterSec: 7 } } },
  })
})
