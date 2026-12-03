import { expect, test } from 'bun:test'
import type { SessionGrant } from '../../domain/session'
import { memoryStore } from '../../tests/fakes'
import { createRefresher } from './refresher'
import { createSessionStore } from './session-store'

const session = (n: number) => ({ accessToken: `a${n}`, refreshToken: `r${n}`, accessExpiresAt: 0 })

const setup = () => {
  const sessions = createSessionStore(memoryStore())
  sessions.save(session(1))
  const asked: string[] = []
  const answers: ((grant: SessionGrant) => void)[] = []
  const exchange = (refreshToken: string) =>
    new Promise<SessionGrant>((resolve) => {
      asked.push(refreshToken)
      answers.push(resolve)
    })
  const refresh = createRefresher({ sessions, exchange, now: () => 0 })
  // answer(i, n) answers the i-th exchange asked with the grant for session n.
  const answer = (index: number, to: number) => answers[index]?.({ accessToken: `a${to}`, refreshToken: `r${to}`, expiresIn: 900 })
  return { sessions, refresh, asked, answer }
}

test('a refresh answered after a sign-out does not sign the person back in', async () => {
  const { sessions, refresh, answer } = setup()
  let changes = 0
  sessions.onSignInOrOut(() => changes++)
  const pending = refresh('a1')
  sessions.clear()
  answer(0, 2)
  expect(await pending).toBe(false)
  expect(sessions.load()).toBeNull()
  expect(changes).toBe(1)
})

test('a refresh answered after another sign-in keeps the new session and does not retry as it', async () => {
  const { sessions, refresh, answer } = setup()
  const pending = refresh('a1')
  sessions.clear()
  sessions.save(session(3))
  answer(0, 2)
  expect(await pending).toBe(false)
  expect(sessions.load()?.refreshToken).toBe('r3')
})

test('a refresh of the current session keeps the rotated tokens', async () => {
  const { sessions, refresh, answer } = setup()
  const pending = refresh('a1')
  answer(0, 2)
  expect(await pending).toBe(true)
  expect(sessions.load()?.refreshToken).toBe('r2')
})

test('a request sent before a refresh of the same sign-in retries with the rotated token', async () => {
  const { refresh, answer } = setup()
  const first = refresh('a1')
  answer(0, 2)
  await first
  expect(await refresh('a1')).toBe(true)
})

test('a request sent as an earlier account is not retried as the one signed in now', async () => {
  const { sessions, refresh } = setup()
  sessions.clear()
  sessions.save(session(3))
  expect(await refresh('a1')).toBe(false)
})

test('a token rotated under one sign-in does not retry under the next', async () => {
  const { sessions, refresh, answer } = setup()
  const first = refresh('a1')
  answer(0, 2)
  await first
  sessions.clear()
  sessions.save(session(3))
  expect(await refresh('a1')).toBe(false)
})

test('a request of the new sign-in does not join the exchange of the one before', async () => {
  const { sessions, refresh, asked, answer } = setup()
  const x = refresh('a1')
  sessions.clear()
  sessions.save(session(3))
  const y = refresh('a3')
  expect(asked).toEqual(['r1', 'r3'])
  answer(0, 2)
  answer(1, 4)
  expect([await x, await y]).toEqual([false, true])
  expect(sessions.load()?.refreshToken).toBe('r4')
})

test('freeze waits for the exchange in flight', async () => {
  const { sessions, refresh, answer } = setup()
  void refresh('a1')
  let done = false
  const waiting = refresh.freeze().then(() => (done = true))
  await Promise.resolve()
  expect(done).toBe(false)
  answer(0, 2)
  await waiting
  expect(sessions.load()?.refreshToken).toBe('r2')
})

test('freeze gives up after its timeout when the exchange hangs', async () => {
  const { refresh } = setup()
  void refresh('a1')
  await refresh.freeze(10)
})

test('after freeze no new exchange starts, so the refresh token a sign-out reads stays the last one', async () => {
  const { sessions, refresh, asked } = setup()
  await refresh.freeze()
  expect(await refresh('a1')).toBe(false)
  expect(asked).toEqual([])
  expect(sessions.load()?.refreshToken).toBe('r1')
})

test('a new sign-in is not frozen by the sign-out before it', async () => {
  const { sessions, refresh, asked } = setup()
  await refresh.freeze()
  sessions.clear()
  sessions.save(session(3))
  void refresh('a3')
  expect(asked).toEqual(['r3'])
})
