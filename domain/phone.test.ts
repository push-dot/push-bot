import { expect, test } from 'bun:test'
import { failureFrom } from './errors'
import { mapPhoneAuthError } from './phone'

test('server codes map to what the screen does next', () => {
  const of = (status: number, code: string, message = '', details: unknown = null) =>
    mapPhoneAuthError(failureFrom(status, { error: { code, message, details } }))
  expect(of(429, 'RATE_LIMITED', 'too many attempts')).toEqual({ kind: 'too-many' })
  expect(of(429, 'RATE_LIMITED', 'wait', { retryAfterSec: 40 })).toEqual({ kind: 'cooldown', retryAfterSec: 40 })
  expect(of(429, 'RATE_LIMITED')).toEqual({ kind: 'cooldown', retryAfterSec: 168 })
  // The per-IP daily limit waits up to a day: it is no cooldown, no code went out.
  expect(of(429, 'RATE_LIMITED', 'wait', { retryAfterSec: 86400 })).toEqual({ kind: 'send-limit' })
  expect(of(409, 'PHONE_TAKEN')).toEqual({ kind: 'taken' })
  expect(of(500, 'WHATEVER')).toEqual({ kind: 'unknown' })
})
