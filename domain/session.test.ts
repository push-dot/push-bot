import { describe, expect, test } from 'bun:test'
import { isAccessExpiring, parseSession, sessionFromGrant } from './session'

describe('session', () => {
  test('a grant expires expiresIn seconds after it was received', () => {
    expect(sessionFromGrant({ accessToken: 'a', refreshToken: 'r', expiresIn: 900 }, 1_000)).toEqual({
      accessToken: 'a',
      refreshToken: 'r',
      accessExpiresAt: 901_000,
    })
  })

  test('access counts as expiring within the last minute', () => {
    const session = { accessToken: 'a', refreshToken: 'r', accessExpiresAt: 100_000 }
    expect(isAccessExpiring(session, 39_999)).toBe(false)
    expect(isAccessExpiring(session, 40_000)).toBe(true)
  })

  test('a stored session round-trips and anything else reads as signed out', () => {
    const session = { accessToken: 'a', refreshToken: 'r', accessExpiresAt: 1 }
    expect(parseSession(JSON.stringify(session))).toEqual(session)
    expect(parseSession(null)).toBeNull()
    expect(parseSession('not json')).toBeNull()
    expect(parseSession(JSON.stringify({ accessToken: 'a', refreshToken: '', accessExpiresAt: 1 }))).toBeNull()
    expect(parseSession(JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: '1' }))).toBeNull()
  })
})
