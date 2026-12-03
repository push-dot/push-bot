import { expect, test } from 'bun:test'
import { failureFrom } from './errors'
import { mapPhoneAuthError } from './phone'

test('server codes map to what the screen does next', () => {
  const of = (status: number, code: string, message = '', details: unknown = null) =>
    mapPhoneAuthError(failureFrom(status, { error: { code, message, details } }))
  expect(of(429, 'RATE_LIMITED', 'too many attempts')).toEqual({ kind: 'too-many' })
  expect(of(429, 'RATE_LIMITED', 'wait', { retryAfterSec: 40 })).toEqual({ kind: 'cooldown', retryAfterSec: 40 })
  expect(of(429, 'RATE_LIMITED')).toEqual({ kind: 'cooldown', retryAfterSec: 168 })
  // fo-mobile caps no wait: a day's limit is a cooldown too.
  expect(of(429, 'RATE_LIMITED', 'wait', { retryAfterSec: 86400 })).toEqual({ kind: 'cooldown', retryAfterSec: 86400 })
  expect(of(409, 'PHONE_TAKEN')).toEqual({ kind: 'taken' })
  expect(of(500, 'WHATEVER')).toEqual({ kind: 'unknown' })
})
