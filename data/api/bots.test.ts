import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'

const BASE = 'https://api.test/api/v1'
const setup = (route: Parameters<typeof fakeServer>[0]) => {
  const server = fakeServer(route)
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: 9_000_000 }) })
  return { ...server, bots: createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => 1 }).bots }
}

describe('bots api', () => {
  test('list keeps the plan limit; get and update unwrap data', async () => {
    const { bots, calls } = setup(({ url, method }) => {
      if (method === 'GET' && url === `${BASE}/bots`)
        return json(200, { data: [], limit: { plan: 'FREE', max: 3, used: 0, table: { FREE: 3, PRO: 10, ULTRA: null } } })
      if (method === 'PATCH') return json(200, { data: { id: 'b1', revision: 4 } })
      return json(200, { data: { id: 'b1' } })
    })
    expect((await bots.list()).limit?.max).toBe(3)
    expect(await bots.update('b1', { expectedRevision: 3, notificationsMuted: true })).toMatchObject({ id: 'b1', revision: 4 })
    expect(calls[1]).toMatchObject({ method: 'PATCH', url: `${BASE}/bots/b1`, body: { expectedRevision: 3, notificationsMuted: true } })
  })
  test('routes: revoke encodes the host, notifications filter by source', async () => {
    const { bots, calls } = setup(() => json(200, { data: [], page: { nextCursor: null, hasMore: false } }))
    await bots.revokeSite('b1', 'a b.com').catch(() => undefined)
    await bots.notifications(50)
    await bots.searchPostings('토스', 20)
    await bots.linkPreview('https://x.com/1')
    expect(calls.map((c) => `${c.method} ${c.url.replace(BASE, '')}`)).toEqual([
      'DELETE /bots/b1/site-grants/a%20b.com',
      'GET /me/notifications?source=bot&limit=50',
      `GET /postings?q=${encodeURIComponent('토스')}&limit=20`,
      'POST /bots/link-preview',
    ])
  })
  test('a bot or schedule id cannot reach another path', async () => {
    const { bots, calls } = setup(() => json(200, { data: {} }))
    await bots.get('../me')
    await bots.markRead('b1?x=1')
    await bots.updateSchedule('b/1', 's#1', { enabled: false } as never)
    await bots.removeSchedule('b1', '../s')
    expect(calls.map((c) => `${c.method} ${c.url.replace(BASE, '')}`)).toEqual([
      'GET /bots/..%2Fme',
      'POST /bots/b1%3Fx%3D1/read',
      'PATCH /bots/b%2F1/schedules/s%231',
      'DELETE /bots/b1/schedules/..%2Fs',
    ])
  })
})
