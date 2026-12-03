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
  expect(await pending).toBe(false)
  expect(sessions.load()?.refreshToken).toBe('r3')
})

test('a request sent as an earlier account is not retried as the one signed in now', async () => {
  const { sessions, refresh } = setup()
  sessions.clear()
  sessions.save(session(3))
  expect(await refresh('a1')).toBe(false)
})

test('a request sent before a refresh of the same session retries with the rotated token', async () => {
  const { sessions, refresh, answer } = setup()
  const first = refresh('a1')
  answer()
  await first
  expect(sessions.load()?.accessToken).toBe('a2')
  expect(await refresh('a1')).toBe(true)
})

test('settled waits for the exchange in flight', async () => {
  const { sessions, refresh, answer } = setup()
  void refresh('a1')
  let done = false
  const waiting = refresh.settled().then(() => (done = true))
  await Promise.resolve()
  expect(done).toBe(false)
  answer()
  await waiting
  expect(sessions.load()?.refreshToken).toBe('r2')
})

test('a refresh of the current session keeps the rotated tokens', async () => {
  const { sessions, refresh, answer } = setup()
  const pending = refresh('a1')
  answer()
  expect(await pending).toBe(true)
  expect(sessions.load()?.refreshToken).toBe('r2')
})
