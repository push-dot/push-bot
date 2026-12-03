import { describe, expect, test } from 'bun:test'
import { DomainError } from '../../domain/errors'
import { type Call, fakeServer, json, memoryStore, type Route } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { PUSH_TOKEN_SECRET } from '../push-devices'
import { createServices } from '../services'
import { isReauthRequired } from './me'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const signedIn = (pushToken: string | null) =>
  memoryStore({
    [SESSION_SECRET]: JSON.stringify({ accessToken: 'a1', refreshToken: 'r1', accessExpiresAt: NOW + 600_000 }),
    ...(pushToken ? { [PUSH_TOKEN_SECRET]: pushToken } : {}),
  })

const setup = (route: Route, pushToken: string | null = null) => {
  const server = fakeServer(route)
  const store = signedIn(pushToken)
  const services = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
  return { ...server, ...services, store }
}

const at = (calls: Call[], method: string, path: string) => calls.find((c) => c.method === method && c.url === `${BASE}/${path}`)

describe('me api', () => {
  test('memories: list, edit, remove one, clear all', async () => {
    const { me, calls } = setup(({ method }) =>
      method === 'DELETE' ? json(204, undefined) : json(200, { data: method === 'GET' ? [{ id: 'm1', text: 'a' }] : { id: 'm1', text: 'b' } }),
    )
    expect(await me.memories()).toEqual([{ id: 'm1', text: 'a' } as never])
    await me.updateMemory('m1', 'b')
    await me.removeMemory('m1')
    await me.clearMemories()
    expect(at(calls, 'PATCH', 'me/memories/m1')?.body).toEqual({ text: 'b' })
    expect(at(calls, 'DELETE', 'me/memories/m1')).toBeDefined()
    expect(at(calls, 'DELETE', 'me/memories')).toBeDefined()
  })

  test('verifyPurchase posts the signedTransaction to billing/iap/verify with an Idempotency-Key and answers the plan', async () => {
    const { me, calls } = setup(() => json(200, { data: { plan: 'ULTRA', periodEndsAt: '2027-01-03T00:00:00Z' } }))
    const body = { platform: 'APP_STORE' as const, productId: 'push.bot.ultra.monthly', signedTransaction: 'jws' }
    expect(await me.verifyPurchase(body)).toEqual({ plan: 'ULTRA', periodEndsAt: '2027-01-03T00:00:00Z' })
    const call = at(calls, 'POST', 'billing/iap/verify')
    expect(call?.body).toEqual(body)
    expect(call?.headers['Idempotency-Key']).toBeTruthy()
  })

  test('a refused verify is a DomainError with push-be’s code', async () => {
    const { me } = setup(() => json(503, { error: { code: 'PAYMENTS_DISABLED', message: 'payments are not open yet' } }))
    const error = await me.verifyPurchase({ platform: 'APP_STORE', productId: 'push.bot.pro.monthly', signedTransaction: 'jws' }).catch((e) => e)
    expect(error).toBeInstanceOf(DomainError)
    expect((error as DomainError).failure.code).toBe('PAYMENTS_DISABLED')
  })

  test('consents: reference data and marketing are two puts', async () => {
    const { me, calls } = setup(() => json(200, { data: { referenceData: true, updatedAt: null, terms: { marketing: false, marketingAt: 'x' } } }))
    expect((await me.consents()).referenceData).toBe(true)
    await me.updateReference(false)
    await me.updateMarketing(true)
    expect(at(calls, 'PUT', 'me/consents')?.body).toEqual({ referenceData: false })
    expect(at(calls, 'PUT', 'me/consents/terms')?.body).toEqual({ marketing: true })
  })

  test('invites: reads the left count and creates a link', async () => {
    const { me, calls } = setup(({ url, method }) =>
      url.endsWith('/me/bot-access')
        ? json(200, { data: { status: 'ADMITTED', invitesLeft: 2 } })
        : json(method === 'POST' ? 201 : 200, {
            data: method === 'POST' ? { code: 'ABCD2345', url: 'pushbot://invite/ABCD2345', createdAt: 'x', usedAt: null } : [],
          }),
    )
    expect((await me.botAccess()).invitesLeft).toBe(2)
    expect((await me.createInvite()).url).toBe('pushbot://invite/ABCD2345')
    expect(at(calls, 'POST', 'me/bot-access/invites')).toBeDefined()
  })

  test('logout removes this app’s push device, sends the refresh and push tokens, then clears the session', async () => {
    const { me, calls, sessions, store } = setup(() => json(204, undefined), 'ExponentPushToken[a]')
    await me.logout()
    expect(calls.map((c) => `${c.method} ${c.url.slice(BASE.length)}`)).toEqual(['DELETE /me/devices/ExponentPushToken%5Ba%5D', 'POST /auth/logout'])
    expect(at(calls, 'POST', 'auth/logout')?.body).toEqual({ refreshToken: 'r1', pushToken: 'ExponentPushToken[a]' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
    expect(sessions.load()).toBeNull()
  })

  test('logout sends the push token even when the device delete fails', async () => {
    const { me, calls, store } = setup(
      ({ method }) => (method === 'DELETE' ? json(500, { error: { code: 'X', message: 'boom' } }) : json(204, undefined)),
      'tok',
    )
    await me.logout()
    expect(at(calls, 'POST', 'auth/logout')?.body).toEqual({ refreshToken: 'r1', pushToken: 'tok' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('logout clears the session even when the server fails', async () => {
    const { me, sessions } = setup(() => json(500, { error: { code: 'X', message: 'boom' } }))
    await expect(me.logout()).rejects.toBeInstanceOf(DomainError)
    expect(sessions.load()).toBeNull()
  })

  test('reauthenticate verifies the phone code and keeps the fresh session', async () => {
    const { me, sessions, calls } = setup(({ url }) =>
      url.endsWith('/me/contact')
        ? json(200, { data: { phone: '010-1234-5678' } })
        : json(200, { data: { accessToken: 'a2', refreshToken: 'r2', expiresIn: 900, created: false } }),
    )
    await me.reauthenticate('123456')
    expect(at(calls, 'POST', 'auth/phone/verify')?.body).toEqual({ phone: '+821012345678', code: '123456' })
    expect(sessions.load()?.accessToken).toBe('a2')
  })

  test('delete account calls DELETE /me and clears the session; REAUTH_REQUIRED is recognised', async () => {
    const ok = setup(() => json(204, undefined))
    await ok.me.deleteAccount()
    expect(at(ok.calls, 'DELETE', 'me')).toBeDefined()
    expect(ok.sessions.load()).toBeNull()

    const stale = setup(() => json(403, { error: { code: 'REAUTH_REQUIRED', message: 'sign in again' } }))
    const error = await stale.me.deleteAccount().catch((e: unknown) => e)
    expect(isReauthRequired(error)).toBe(true)
    expect(stale.sessions.load()).not.toBeNull()
  })

  test('send code refuses without a phone on the account and sends nothing', async () => {
    const { me, calls } = setup(({ url }) => (url.endsWith('/me/contact') ? json(200, { data: { phone: null } }) : json(200, { data: {} })))
    const error = await me.sendCode().catch((e: unknown) => e)
    expect((error as DomainError).failure.code).toBe('PHONE_MISSING')
    expect(at(calls, 'POST', 'auth/phone/send')).toBeUndefined()
  })
})
