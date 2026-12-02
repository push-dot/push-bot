import { expect, test } from 'bun:test'
import { memoryStore } from '../../tests/fakes'
import { createSessionStore } from './session-store'

const session = (accessToken: string) => ({ accessToken, refreshToken: 'r', accessExpiresAt: 1 })

test('listeners hear sign-in and sign-out, not a token refresh', () => {
  const sessions = createSessionStore(memoryStore())
  const heard: string[] = []
  const stop = sessions.onSignInOrOut(() => heard.push(sessions.load() ? 'in' : 'out'))
  sessions.save(session('a'))
  sessions.save(session('b'))
  sessions.clear()
  sessions.clear()
  stop()
  sessions.save(session('c'))
  expect(heard).toEqual(['in', 'out'])
})
