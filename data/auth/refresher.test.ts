import { expect, test } from 'bun:test'
import { memoryStore } from '../../tests/fakes'
import { createRefresher } from './refresher'
import { createSessionStore } from './session-store'

const session = (n: number) => ({ accessToken: `a${n}`, refreshToken: `r${n}`, accessExpiresAt: 0 })

const setup = () => {
  const sessions = createSessionStore(memoryStore())
  sessions.save(session(1))
  let answer: (grant: { accessToken: string; refreshToken: string; expiresIn: number }) => void = () => {}
  const exchange = () => new Promise<{ accessToken: string; refreshToken: string; expiresIn: number }>((resolve) => (answer = resolve))
  const refresh = createRefresher({ sessions, exchange, now: () => 0 })
  return { sessions, refresh, answer: () => answer({ accessToken: 'a2', refreshToken: 'r2', expiresIn: 900 }) }
}

test('a refresh answered after a sign-out does not sign the person back in', async () => {
  const { sessions, refresh, answer } = setup()
  let changes = 0
  sessions.onSignInOrOut(() => changes++)
  const pending = refresh('a1')
  sessions.clear()
  answer()
  expect(await pending).toBe(false)
  expect(sessions.load()).toBeNull()
  expect(changes).toBe(1)
})

test('a refresh answered after another sign-in keeps the new session', async () => {
  const { sessions, refresh, answer } = setup()
  const pending = refresh('a1')
  sessions.clear()
  sessions.save(session(3))
  answer()
  expect(await pending).toBe(true)
  expect(sessions.load()?.refreshToken).toBe('r3')
})

test('a refresh of the current session keeps the rotated tokens', async () => {
  const { sessions, refresh, answer } = setup()
  const pending = refresh('a1')
  answer()
  expect(await pending).toBe(true)
  expect(sessions.load()?.refreshToken).toBe('r2')
})
