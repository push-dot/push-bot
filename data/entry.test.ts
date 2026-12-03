import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryFs, memoryStore, type Route } from '../tests/fakes'
import { INVITE_SECRET } from './auth/invite-store'
import { SESSION_SECRET } from './auth/session-store'
import { PUSH_TOKEN_SECRET } from './push-devices'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const signedIn = { [SESSION_SECRET]: JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) }
const signedTerms = { version: '1.0', age14At: 'x', serviceTermsAt: 'x', privacyAt: 'x', marketing: false, marketingAt: null }
const consent = (terms: unknown = signedTerms) => json(200, { data: { referenceData: false, updatedAt: null, terms } })
const access = (status: string, source: string | null = null) =>
  json(200, { data: { status, source, invitesLeft: status === 'ADMITTED' ? 2 : 0, phoneVerified: true, joinedAt: null, admittedAt: null } })
const error = (status: number, code: string, message = code, details?: unknown) => json(status, { error: { code, message, details } })

const setup = (route: Route, secrets: Record<string, string> = signedIn) => {
  const store = memoryStore(secrets)
  const server = fakeServer(route)
  const { entry } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
  const paths = () => server.calls.map((c) => `${c.method} ${c.url.replace(BASE, '')}`)
  return { entry, store, calls: server.calls, paths }
}

const router =
  (routes: Record<string, () => Response>): Route =>
  ({ url, method }) =>
    routes[`${method} ${url.replace(BASE, '')}`]?.() ?? error(404, 'NOT_FOUND')

describe('entry access', () => {
  test('no session is the phone step and asks nothing', async () => {
    const { entry, calls } = setup(() => error(500, 'X'), {})
    expect(await entry.access()).toEqual({ kind: 'signedOut', step: 'phone', inviteFailed: false })
    expect(calls).toHaveLength(0)
  })

  test('a session without current terms is the terms step', async () => {
    const { entry, paths } = setup(router({ 'GET /me/consents': () => consent({ ...signedTerms, version: '0.9' }) }))
    expect(await entry.access()).toEqual({ kind: 'signedOut', step: 'terms', inviteFailed: false })
    expect(paths()).toEqual(['GET /me/consents'])
  })

  test('an admitted account goes in and sends the push-bot header', async () => {
    const { entry, calls } = setup(router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('ADMITTED', 'OPEN') }))
    expect(await entry.access()).toEqual({ kind: 'admitted', step: '', inviteFailed: false })
    expect(calls.every((c) => c.headers['X-Client-App'] === 'push-bot')).toBe(true)
  })

  test('a new account asks for a seat and is admitted when one is open', async () => {
    const { entry, paths } = setup(
      router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('NONE'), 'POST /me/bot-access': () => access('ADMITTED', 'OPEN') }),
    )
    expect((await entry.access()).kind).toBe('admitted')
    expect(paths()).toEqual(['GET /me/consents', 'GET /me/bot-access', 'POST /me/bot-access'])
  })

  test('a full house puts the account on the waiting list, and a waiting account is not applied again', async () => {
    const full = setup(
      router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('NONE'), 'POST /me/bot-access': () => access('WAITLISTED') }),
    )
    expect((await full.entry.access()).kind).toBe('waiting')
    const waiting = setup(router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('WAITLISTED') }))
    expect((await waiting.entry.access()).kind).toBe('waiting')
    expect(waiting.paths()).not.toContain('POST /me/bot-access')
  })

  test('a saved invite is redeemed before any seat is asked for, then forgotten', async () => {
    const { entry, paths, calls, store } = setup(
      router({
        'GET /me/consents': () => consent(),
        'GET /me/bot-access': () => access('NONE'),
        'POST /me/bot-access/redeem': () => access('ADMITTED', 'INVITE'),
      }),
      { ...signedIn, [INVITE_SECRET]: 'ABCD1234' },
    )
    expect((await entry.access()).kind).toBe('admitted')
    expect(paths()).toEqual(['GET /me/consents', 'GET /me/bot-access', 'POST /me/bot-access/redeem'])
    expect(calls[2]?.body).toEqual({ code: 'ABCD1234' })
    expect(store.get(INVITE_SECRET)).toBeNull()
  })

  test('a used invite is dropped and the account still lines up for a seat, with a note', async () => {
    const { entry, store } = setup(
      router({
        'GET /me/consents': () => consent(),
        'GET /me/bot-access': () => access('NONE'),
        'POST /me/bot-access/redeem': () => error(409, 'INVITE_USED'),
        'POST /me/bot-access': () => access('WAITLISTED'),
      }),
      { ...signedIn, [INVITE_SECRET]: 'ABCD1234' },
    )
    expect(await entry.access()).toEqual({ kind: 'waiting', step: '', inviteFailed: true })
    expect(store.get(INVITE_SECRET)).toBeNull()
  })

  test('a network failure while redeeming keeps the invite for the next try', async () => {
    const { entry, store } = setup(
      router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('NONE'), 'POST /me/bot-access/redeem': () => error(503, 'DOWN') }),
      { ...signedIn, [INVITE_SECRET]: 'ABCD1234' },
    )
    await expect(entry.access()).rejects.toThrow()
    expect(store.get(INVITE_SECRET)).toBe('ABCD1234')
  })
})

describe('entry cache', () => {
  test('an admitted person is not asked again, until the session ends', async () => {
    const { entry, paths } = setup(
      router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('ADMITTED', 'OPEN'), 'POST /auth/logout': () => json(204, undefined) }),
    )
    await entry.access()
    await entry.access()
    expect(paths()).toEqual(['GET /me/consents', 'GET /me/bot-access'])
    await entry.signOut(memoryFs())
    expect((await entry.access()).kind).toBe('signedOut')
  })
})

describe('entry invite and waiting', () => {
  test('a rate-limited redeem keeps the invite and fails the read so the person can retry', async () => {
    const { entry, store } = setup(
      router({
        'GET /me/consents': () => consent(),
        'GET /me/bot-access': () => access('NONE'),
        'POST /me/bot-access/redeem': () => error(429, 'RATE_LIMITED'),
      }),
      { ...signedIn, [INVITE_SECRET]: 'ABCD1234' },
    )
    await expect(entry.access()).rejects.toThrow()
    expect(store.get(INVITE_SECRET)).toBe('ABCD1234')
  })

  test('signing out removes this app’s push device and sends its token with the logout', async () => {
    const { entry, store, calls, paths } = setup(
      router({ 'DELETE /me/devices/tok-1': () => json(204, undefined), 'POST /auth/logout': () => json(204, undefined) }),
      {
        ...signedIn,
        [PUSH_TOKEN_SECRET]: 'tok-1',
      },
    )
    await entry.signOut(memoryFs())
    expect(paths()).toEqual(['DELETE /me/devices/tok-1', 'POST /auth/logout'])
    expect(calls.at(-1)?.body).toEqual({ refreshToken: 'r', app: 'push-bot', pushToken: 'tok-1' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('a refused device delete still logs out with the push token, so push-be removes the row there', async () => {
    const { entry, store, calls, paths } = setup(router({ 'POST /auth/logout': () => json(204, undefined) }), { ...signedIn, [PUSH_TOKEN_SECRET]: 'tok-1' })
    await entry.signOut(memoryFs())
    expect(paths()).toEqual(['DELETE /me/devices/tok-1', 'POST /auth/logout'])
    expect(calls.at(-1)?.body).toEqual({ refreshToken: 'r', app: 'push-bot', pushToken: 'tok-1' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('signing out during a token refresh logs out with the rotated token, not the spent one', async () => {
    let release: () => void = () => {}
    const exchanged = new Promise<void>((resolve) => (release = resolve))
    const grant = { data: { accessToken: 'a2', refreshToken: 'r2', expiresIn: 900 } }
    const { entry, calls } = setup((call) => {
      if (call.url.endsWith('/auth/refresh')) return exchanged.then(() => json(200, grant)) as unknown as Response
      return call.headers.Authorization === 'Bearer a' && call.url.endsWith('/me/consents') ? error(401, 'UNAUTHORIZED') : json(204, undefined)
    }, signedIn)
    void entry.access().catch(() => undefined)
    await new Promise((resolve) => setTimeout(resolve, 0))
    const out = entry.signOut(memoryFs())
    release()
    await out
    expect(calls.find((c) => c.url.endsWith('/auth/logout'))?.body).toEqual({ refreshToken: 'r2', app: 'push-bot' })
  })

  test('signing out starts no refresh of its own, so the logout carries the refresh token it read', async () => {
    const { entry, calls } = setup(
      (call) => {
        if (call.url.endsWith('/auth/refresh')) return json(200, { data: { accessToken: 'a2', refreshToken: 'r2', expiresIn: 900 } })
        return call.method === 'DELETE' ? error(401, 'UNAUTHORIZED') : json(204, undefined)
      },
      { ...signedIn, [PUSH_TOKEN_SECRET]: 'tok-1' },
    )
    await entry.signOut(memoryFs())
    expect(calls.some((c) => c.url.endsWith('/auth/refresh'))).toBe(false)
    expect(calls.find((c) => c.url.endsWith('/auth/logout'))?.body).toEqual({ refreshToken: 'r', app: 'push-bot', pushToken: 'tok-1' })
  })

  test('signing out without a push token still names push-bot, so push-be leaves the Push app’s devices alone', async () => {
    const { entry, calls } = setup(router({ 'POST /auth/logout': () => json(204, undefined) }))
    await entry.signOut(memoryFs())
    expect(calls.map((c) => [c.method, c.url.replace(BASE, ''), c.body])).toEqual([['POST', '/auth/logout', { refreshToken: 'r', app: 'push-bot' }]])
  })

  test('signing out removes the files shared from this account, from this launch or an earlier one', async () => {
    const { entry } = setup(router({ 'POST /auth/logout': () => json(204, undefined) }))
    const fs = memoryFs({
      'app:/cache/share/a1/이력서.pdf': new Uint8Array(1),
      'app:/cache/share/b2/r.pdf': new Uint8Array(1),
      'app:/tmp/upload/x': new Uint8Array(1),
    })
    await entry.signOut(fs)
    expect([...fs.files.keys()]).toEqual(['app:/tmp/upload/x'])
  })

  test('a deleted account leaves no session, invite, push token or shared file, and asks nothing more', async () => {
    const { entry, store, calls } = setup(() => error(500, 'X'), { ...signedIn, [INVITE_SECRET]: 'ABCD1234', [PUSH_TOKEN_SECRET]: 'tok-1' })
    const fs = memoryFs({ 'app:/cache/share/a1/r.pdf': new Uint8Array(1) })
    await entry.accountDeleted(fs)
    expect([store.get(SESSION_SECRET), store.get(INVITE_SECRET), store.get(PUSH_TOKEN_SECRET)]).toEqual([null, null, null])
    expect(fs.files.size).toBe(0)
    expect(calls).toHaveLength(0)
  })

  test('signing out forgets a saved invite', async () => {
    const { entry, store } = setup(router({ 'POST /auth/logout': () => json(204, undefined) }), { ...signedIn, [INVITE_SECRET]: 'ABCD1234' })
    await entry.signOut(memoryFs())
    expect(store.get(INVITE_SECRET)).toBeNull()
  })

  test('a waiting person is re-read only after the wait, a recheck, or a new invite', async () => {
    const { entry, paths } = setup(router({ 'GET /me/consents': () => consent(), 'GET /me/bot-access': () => access('WAITLISTED') }))
    await entry.access()
    await entry.access()
    expect(paths()).toHaveLength(2)
    entry.recheck()
    await entry.access()
    expect(paths()).toHaveLength(4)
    entry.openLink('pushbot://invite/abcd1234')
    await entry.access()
    expect(paths()).toHaveLength(7)
  })
})

describe('entry phone login', () => {
  test('sending a code reports when the next one may be asked for', async () => {
    const { entry, calls } = setup(router({ 'POST /auth/phone/send': () => json(200, { data: { cooldownSeconds: 60, expiresAt: 'x' } }) }), {})
    expect(await entry.sendCode('+821012345678')).toMatchObject({ ok: true, retryAfterSec: 60 })
    expect(calls[0]?.body).toEqual({ phone: '+821012345678' })
  })

  test('a send inside the cooldown carries the server wait', async () => {
    const { entry } = setup(router({ 'POST /auth/phone/send': () => error(429, 'RATE_LIMITED', 'slow down', { retryAfterSec: 30 }) }), {})
    expect(await entry.sendCode('+821012345678')).toMatchObject({ ok: false, kind: 'cooldown', retryAfterSec: 30 })
  })

  test('a send past the daily limit is a refusal with words, not a cooldown', async () => {
    const { entry } = setup(router({ 'POST /auth/phone/send': () => error(429, 'RATE_LIMITED', 'daily', { retryAfterSec: 80000 }) }), {})
    expect(await entry.sendCode('+821012345678')).toMatchObject({
      ok: false,
      kind: 'send-limit',
      message: '인증번호를 너무 많이 받았어요. 잠시 뒤에 다시 시도해 주세요.',
      retryAfterSec: 0,
    })
  })

  test('a right code saves the session; a wrong or expired one says so in the fo-mobile words', async () => {
    const good = setup(
      router({
        'POST /auth/phone/verify': () => json(200, { data: { accessToken: 'A', refreshToken: 'R', expiresIn: 900, created: true, user: { id: 'u' } } }),
      }),
      {},
    )
    expect((await good.entry.verifyCode('+821012345678', '123456')).ok).toBe(true)
    expect(good.store.get(SESSION_SECRET)).toContain('"accessToken":"A"')
    const empty = setup(router({ 'POST /auth/phone/verify': () => json(200, { data: { created: true } }) }), {})
    expect((await empty.entry.verifyCode('+821012345678', '123456')).ok).toBe(false)
    expect(empty.store.get(SESSION_SECRET)).toBeNull()
    const wrong = setup(router({ 'POST /auth/phone/verify': () => error(400, 'PHONE_CODE_INVALID') }), {})
    expect(await wrong.entry.verifyCode('+821012345678', '000000')).toMatchObject({
      ok: false,
      kind: 'invalid',
      message: '인증번호가 맞지 않아요. 다시 확인해 주세요.',
    })
    expect(wrong.store.get(SESSION_SECRET)).toBeNull()
    const old = setup(router({ 'POST /auth/phone/verify': () => error(400, 'PHONE_CODE_EXPIRED') }), {})
    expect(await old.entry.verifyCode('+821012345678', '000000')).toMatchObject({ kind: 'expired', message: '인증번호가 만료됐어요. 새 번호를 받아 주세요.' })
  })

  test('too many wrong tries blocks the code', async () => {
    const { entry } = setup(router({ 'POST /auth/phone/verify': () => error(429, 'RATE_LIMITED', 'too many attempts') }), {})
    expect((await entry.verifyCode('+821012345678', '000000')).kind).toBe('too-many')
  })
})

describe('entry terms and sign out', () => {
  test('agreeing sends the three required terms with the marketing choice and the legal version', async () => {
    const { entry, calls } = setup(router({ 'PUT /me/consents/terms': () => consent() }))
    expect(await entry.agreeTerms(true)).toEqual({ ok: true, message: '' })
    expect(calls[0]?.body).toEqual({ age14: true, serviceTerms: true, privacy: true, marketing: true, termsVersion: '1.0' })
  })

  test('a failed agreement says to try again', async () => {
    const { entry } = setup(router({ 'PUT /me/consents/terms': () => error(500, 'X') }))
    expect(await entry.agreeTerms(false)).toEqual({ ok: false, message: '잠시 후 다시 시도해 주세요.' })
  })

  test('sign out forgets the session even when the server cannot be reached', async () => {
    const { entry, store } = setup(router({ 'POST /auth/logout': () => error(503, 'DOWN') }))
    await entry.signOut(memoryFs())
    expect(store.get(SESSION_SECRET)).toBeNull()
  })

  test('an invite link is kept as its code, upper-cased, and opens Bot home; other links name their path', () => {
    const { entry, store } = setup(() => error(500, 'X'), {})
    expect(entry.openLink('pushbot://invite/abcd1234')).toEqual({ path: '/' })
    expect(store.get(INVITE_SECRET)).toBe('ABCD1234')
    expect(entry.openLink('pushbot://bots/b1')).toEqual({ path: '/bots/b1' })
    expect(entry.openLink('pushbot://')).toEqual({ path: '/' })
    expect(entry.openLink('/me/usage')).toEqual({ path: '/me/usage' })
    expect(store.get(INVITE_SECRET)).toBe('ABCD1234')
  })
})
