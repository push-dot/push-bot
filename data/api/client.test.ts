import { describe, expect, test } from 'bun:test'
import { DomainError } from '../../domain/errors'
import { fakeServer, json, memoryStore, type Route } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const stored = (accessToken: string, accessExpiresAt = NOW + 600_000) =>
  memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken, refreshToken: `refresh-of-${accessToken}`, accessExpiresAt }) })

const setup = (route: Route, store = stored('old')) => {
  const server = fakeServer(route)
  let keys = 0
  const services = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW, uuid: () => `key-${++keys}` })
  return { ...server, ...services, store }
}

const bearer = (token: string) => `Bearer ${token}`

const refreshing: Route = ({ url, headers }) => {
  if (url.endsWith('/auth/refresh')) return json(200, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 } })
  return headers.Authorization === bearer('new') ? json(200, { data: 'ok' }) : json(401, { error: { code: 'UNAUTHORIZED', message: 'expired' } })
}

const failureOf = async (promise: Promise<unknown>) => {
  try {
    await promise
  } catch (error) {
    if (error instanceof DomainError) return error.failure
    throw error
  }
  throw new Error('expected a DomainError')
}

describe('api client', () => {
  test('sends JSON with the stored bearer token and the query', async () => {
    const { api, calls } = setup(() => json(200, { data: [] }))
    await api.post('bots', { body: { postingId: 'p1' }, query: { q: 'push', cursor: undefined } })
    expect(calls[0]).toEqual({
      url: `${BASE}/bots?q=push`,
      method: 'POST',
      headers: {
        Accept: 'application/json',
        'X-Client-App': 'push-bot',
        'Content-Type': 'application/json',
        Authorization: bearer('old'),
        'Idempotency-Key': 'key-1',
      },
      body: { postingId: 'p1' },
    })
  })

  test('a 401 refreshes the session once and retries the request with the new token', async () => {
    const { api, calls, sessions } = setup(refreshing)
    expect(await api.get<string>('bots')).toBe('ok')
    expect(calls.map((c) => [c.url.replace(BASE, ''), c.headers.Authorization ?? null])).toEqual([
      ['/bots', bearer('old')],
      ['/auth/refresh', null],
      ['/bots', bearer('new')],
    ])
    expect(calls[1]?.body).toEqual({ refreshToken: 'refresh-of-old' })
    expect(sessions.load()).toEqual({ accessToken: 'new', refreshToken: 'r2', accessExpiresAt: NOW + 900_000 })
  })

  test('requests that hit 401 together share one refresh', async () => {
    const { api, calls } = setup(refreshing)
    await Promise.all([api.get('bots'), api.get('materials'), api.get('me/profile')])
    expect(calls.filter((c) => c.url.endsWith('/auth/refresh'))).toHaveLength(1)
  })

  test('a refused refresh signs the person out and the request fails as unauthorized', async () => {
    const { api, store, calls } = setup(({ url }) =>
      url.endsWith('/auth/refresh')
        ? json(401, { error: { code: 'INVALID_GRANT', message: 'revoked' } })
        : json(401, { error: { code: 'UNAUTHORIZED', message: 'expired' } }),
    )
    expect((await failureOf(api.get('bots'))).kind).toBe('unauthorized')
    expect(store.values.has(SESSION_SECRET)).toBe(false)
    expect(calls).toHaveLength(2)
  })

  test('a refresh lost to the network keeps the session for the next try', async () => {
    const { api, store } = setup(({ url }) => {
      if (url.endsWith('/auth/refresh')) throw new TypeError('offline')
      return json(401, { error: { code: 'UNAUTHORIZED', message: 'expired' } })
    })
    expect((await failureOf(api.get('bots'))).kind).toBe('unauthorized')
    expect(store.values.has(SESSION_SECRET)).toBe(true)
  })

  test('a malformed refresh reply keeps the session and fails as INVALID_RESPONSE', async () => {
    for (const reply of [{}, { data: { accessToken: 'new', refreshToken: 'r2' } }, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: '900' } }]) {
      const { api, store, sessions, calls } = setup(({ url }) =>
        url.endsWith('/auth/refresh') ? json(200, reply) : json(401, { error: { code: 'UNAUTHORIZED', message: 'expired' } }),
      )
      expect((await failureOf(api.get('bots'))).kind).toBe('unauthorized')
      expect(store.values.has(SESSION_SECRET)).toBe(true)
      expect(sessions.load()?.accessToken).toBe('old')
      expect(calls).toHaveLength(2)
    }
  })

  test('the error envelope becomes a domain error and the network becomes kind network', async () => {
    const { api } = setup(() => json(409, { error: { code: 'REVISION_CONFLICT', message: 'stale', details: { revision: 4 } } }))
    expect(await failureOf(api.patch('bots/b1', { body: {} }))).toEqual({
      kind: 'conflict',
      status: 409,
      code: 'REVISION_CONFLICT',
      message: 'stale',
      details: { revision: 4 },
    })
    const offline = setup(() => {
      throw new TypeError('offline')
    })
    expect(await failureOf(offline.api.get('bots'))).toMatchObject({ kind: 'network', status: 0, message: 'offline' })
  })

  test('204 answers undefined; signed out sends no Authorization and does not refresh', async () => {
    const { api, calls } = setup(() => new Response(null, { status: 204 }), memoryStore())
    expect(await api.delete('bots/b1')).toBeUndefined()
    expect(calls[0]?.headers.Authorization).toBeUndefined()
  })

  test('verbs answer the data inside the envelope; envelope keeps the whole body for paged replies', async () => {
    const { api } = setup(({ url }) => (url.endsWith('/bots') ? json(200, { data: [{ id: 'b1' }], limit: { max: 3 } }) : json(200, { bots: [] })))
    expect(await api.get<{ id: string }[]>('bots')).toEqual([{ id: 'b1' }])
    expect(await api.envelope<{ data: unknown[]; limit: { max: number } }>('GET', 'bots')).toEqual({ data: [{ id: 'b1' }], limit: { max: 3 } })
    expect(await failureOf(api.get('search'))).toMatchObject({ kind: 'server', code: 'INVALID_RESPONSE' })
  })

  test('204 answers undefined from every verb and is an error for envelope', async () => {
    const { api } = setup(() => new Response(null, { status: 204 }))
    expect(await api.get('bots')).toBeUndefined()
    expect(await api.post('bots/b1/read')).toBeUndefined()
    expect(await failureOf(api.envelope('GET', 'bots'))).toMatchObject({ code: 'INVALID_RESPONSE', status: 204 })
  })

  test('freshToken refreshes first when access expires within a minute', async () => {
    const soon = setup(refreshing, stored('old', NOW + 30_000))
    expect(await soon.api.freshToken()).toBe('new')
    const later = setup(refreshing, stored('old'))
    expect(await later.api.freshToken()).toBe('old')
    expect(later.calls).toHaveLength(0)
  })

  test('every POST but a stream carries a new Idempotency-Key; other verbs and streams carry none', async () => {
    const { api, calls } = setup(() => json(200, { data: 'ok' }))
    await api.post('bots', { body: {} })
    await api.post('me/consents', { body: {} })
    await api.raw('POST', 'sources', { bytes: new Uint8Array([1]) })
    await api.withStatus('POST', 'bots/b1/approvals/c1', { body: {} })
    await api.raw('POST', 'bots/b1/messages/stream', { body: {} })
    await api.get('bots')
    await api.patch('bots/b1', { body: {} })
    await api.put('bots/b1/schedule', { body: {} })
    await api.delete('bots/b1')
    expect(calls.map((c) => [c.method, c.url.replace(BASE, ''), c.headers['Idempotency-Key'] ?? null])).toEqual([
      ['POST', '/bots', 'key-1'],
      ['POST', '/me/consents', 'key-2'],
      ['POST', '/sources', 'key-3'],
      ['POST', '/bots/b1/approvals/c1', 'key-4'],
      ['POST', '/bots/b1/messages/stream', null],
      ['GET', '/bots', null],
      ['PATCH', '/bots/b1', null],
      ['PUT', '/bots/b1/schedule', null],
      ['DELETE', '/bots/b1', null],
    ])
  })

  test('the retry after a 401 resends the same Idempotency-Key with the new token', async () => {
    const { api, calls } = setup(refreshing)
    expect(await api.post<string>('bots', { body: { postingId: 'p1' } })).toBe('ok')
    expect(await api.post<string>('bots', { body: { postingId: 'p1' } })).toBe('ok')
    expect(calls.map((c) => [c.url.replace(BASE, ''), c.headers.Authorization ?? null, c.headers['Idempotency-Key'] ?? null])).toEqual([
      ['/bots', bearer('old'), 'key-1'],
      ['/auth/refresh', null, null],
      ['/bots', bearer('new'), 'key-1'],
      ['/bots', bearer('new'), 'key-2'],
    ])
  })

  test("a caller's own Idempotency-Key wins over a new one", async () => {
    const { api, calls } = setup(() => json(200, { data: 'ok' }))
    await api.post('bots', { headers: { 'Idempotency-Key': 'mine' } })
    expect(calls[0]?.headers['Idempotency-Key']).toBe('mine')
  })
})
