import { describe, expect, test } from 'bun:test'
import { SESSION_SECRET } from '../data/auth/session-store'
import { createServices } from '../data/services'
import { createBotSources } from '../screens/bots/sources'
import { fakeServer, json, memoryStore, type Route } from './fakes'

const BASE = 'https://api.test/api/v1'
const NOW = new Date('2026-12-03T12:00:00')
const bot = (over: Record<string, unknown> = {}) => ({
  id: 'b1',
  kind: 'company',
  displayName: '토스',
  companyName: '토스',
  color: 'violet',
  postingId: 'p1',
  notificationsMuted: false,
  revision: 3,
  createdAt: '2026-12-01T00:00:00Z',
  lastActivityAt: '2026-12-03T11:30:00',
  lastMessage: null,
  unread: false,
  activity: null,
  outcome: null,
  ...over,
})

const setup = (route: Route) => {
  const server = fakeServer(route)
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: 9_000_000 }) })
  const services = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => 1 })
  return { ...server, services, sources: createBotSources(services, () => NOW) }
}
const sent = (calls: { method: string; url: string }[]) => calls.map((c) => `${c.method} ${c.url.replace(BASE, '')}`)

describe('bot sources', () => {
  test('writes send the revision, the muted flag or color, and answer ok', async () => {
    const { sources, calls } = setup(() => json(200, { data: bot() }))
    expect(await sources.patchBot('b1', 3, 'true', '')).toMatchObject({ ok: true })
    expect(await sources.patchBot('b1', 3, '', 'sky')).toMatchObject({ ok: true })
    expect(calls.map((c) => c.body)).toEqual([
      { expectedRevision: 3, notificationsMuted: true },
      { expectedRevision: 3, color: 'sky' },
    ])
  })
  test('a write sends the newest revision this app has seen, so queued writes do not conflict', async () => {
    const { sources, calls } = setup(() => json(200, { data: bot({ revision: 4 }) }))
    await sources.patchBot('b1', 3, 'true', '')
    await sources.patchBot('b1', 3, '', 'sky')
    await sources.patchBot('b2', 3, 'true', '')
    expect(calls.map((c) => (c.body as { expectedRevision: number }).expectedRevision)).toEqual([3, 4, 3])
  })
  test('a sign-out forgets the revisions', async () => {
    const { sources, calls, services } = setup(() => json(200, { data: bot({ revision: 9 }) }))
    await sources.patchBot('b1', 3, 'true', '')
    services.sessions.clear()
    await sources.patchBot('b1', 3, 'true', '')
    expect(calls.map((c) => (c.body as { expectedRevision: number }).expectedRevision)).toEqual([3, 3])
  })
  test('delete, read, revoke and notification read hit their routes', async () => {
    const { sources, calls } = setup(() => json(200, { data: {} }))
    await sources.deleteBot('b1')
    await sources.markBotRead('b1')
    await sources.revokeSite('b1', 'toss.im')
    await sources.readNotification('n1')
    expect(sent(calls)).toEqual(['DELETE /bots/b1', 'POST /bots/b1/read', 'DELETE /bots/b1/site-grants/toss.im', 'POST /me/notifications/read'])
    expect(calls[3]?.body).toEqual({ ids: ['n1'] })
  })
  test('read all sends the unread Bot notification ids and skips the request when none are unread', async () => {
    const list = (rows: object[]) => setup((_req) => json(200, { data: rows, page: { nextCursor: null, hasMore: false } }))
    const row = (id: string, readAt: string | null) => ({ id, type: 'BOT', title: 't', body: 'b', createdAt: '2026-12-03T00:00:00Z', readAt })
    const some = list([row('n1', null), row('n2', '2026-12-03T01:00:00Z'), row('n3', null)])
    expect(await some.sources.readAllNotifications()).toMatchObject({ ok: true })
    expect(sent(some.calls)).toEqual(['GET /me/notifications?source=bot&limit=50', 'POST /me/notifications/read'])
    expect(some.calls[1]?.body).toEqual({ ids: ['n1', 'n3'] })
    const none = list([row('n2', '2026-12-03T01:00:00Z')])
    await none.sources.readAllNotifications()
    expect(sent(none.calls)).toEqual(['GET /me/notifications?source=bot&limit=50'])
  })
  test('a refused write becomes a reply and a network failure throws', async () => {
    const refusing = setup(() => json(409, { error: { code: 'REVISION_CONFLICT', message: 'x' } }))
    expect(await refusing.sources.patchBot('b1', 1, 'true', '')).toMatchObject({ ok: false, code: 'REVISION_CONFLICT', title: '다시 열어 주세요' })
    const offline = setup(() => {
      throw new Error('offline')
    })
    await expect(offline.sources.deleteBot('b1')).rejects.toThrow()
  })
  test('createBot answers the new id, and a limit as a reply', async () => {
    const created = setup(() => json(201, { data: bot({ id: 'new1' }) }))
    expect(await created.sources.createBot('p1', 'sky')).toMatchObject({ ok: true, botId: 'new1' })
    expect(created.calls[0]?.body).toEqual({ postingId: 'p1', color: 'sky' })
    const full = setup(() => json(403, { error: { code: 'BOT_LIMIT', message: 'x', details: { plan: 'FREE', limit: 3 } } }))
    expect(await full.sources.createBot('p1', 'sky')).toMatchObject({
      ok: false,
      code: 'BOT_LIMIT',
      body: 'FREE에서는 회사 Bot을 3개까지 만들 수 있어요.',
      botId: '',
    })
  })
  test('createSchedule sends a weekday only for weekly, keeps the server refusal and rethrows a network failure', async () => {
    const ok = setup(() => json(200, { data: {} }))
    await ok.sources.createSchedule('b1', '새 공고', 'WEEKLY', 15, 3)
    expect(ok.calls[0]?.body).toEqual({ prompt: '새 공고', cadence: 'WEEKLY', hour: 15, weekday: 3 })
    const full = setup(() => json(403, { error: { code: 'SCHEDULE_LIMIT', message: 'x', details: { limit: 2 } } }))
    expect(await full.sources.createSchedule('b1', 'x', 'DAILY', 9, 1)).toMatchObject({ ok: false, body: '예약은 2개까지 만들 수 있어요' })
    const offline = setup(() => {
      throw new Error('offline')
    })
    await expect(offline.sources.createSchedule('b1', 'x', 'DAILY', 9, 1)).rejects.toThrow()
  })
  test('reads: a failed list answers failed, an unauthorized one throws', async () => {
    const down = setup(() => json(500, { error: { code: 'X', message: 'x' } }))
    expect(await down.sources.bots()).toMatchObject({ loaded: false, failed: true })
    const out = setup(() => json(401, { error: { code: 'UNAUTHORIZED', message: 'x' } }))
    await expect(out.sources.bots()).rejects.toThrow()
  })
  test('search maps bot rows and message hits; a link query previews, a text query searches postings', async () => {
    const { sources, calls } = setup(({ url }) => {
      if (url.includes('/bots/search')) {
        return json(200, {
          data: {
            bots: [{ ...bot(), line: '토스' }],
            botTotal: 1,
            messages: [
              {
                bot: { id: 'b1', kind: 'company', displayName: '토스', color: 'violet' },
                messageId: 'm1',
                at: '2026-12-03T11:00:00',
                role: 'ASSISTANT',
                snippet: '면접',
              },
            ],
            messageTotal: 1,
          },
        })
      }
      if (url.includes('/bots/link-preview')) return json(200, { data: { status: 'not_a_posting' } })
      return json(200, {
        data: [{ id: 'p1', company: '토스', title: '서버', deadline: null, careerMin: 0, careerMax: null }],
        page: { nextCursor: null, hasMore: false },
      })
    })
    const found = await sources.botSearch('토스')
    expect(found).toMatchObject({ botTitle: 'Bot 1', messageTitle: '대화 1', empty: false })
    expect(found.messages[0]).toMatchObject({ botId: 'b1', messageId: 'm1', snippet: '면접' })
    expect(await sources.newSearch('https://x.com/a')).toMatchObject({ isLink: true, linkStatus: 'notAPosting' })
    expect(await sources.newSearch('토스')).toMatchObject({ isLink: false, rows: [{ postingId: 'p1' }] })
    expect(sent(calls).map((c) => c.split('?')[0])).toEqual(['GET /bots/search', 'POST /bots/link-preview', 'GET /postings'])
  })
})
