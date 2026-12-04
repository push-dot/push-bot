import { describe, expect, test } from 'bun:test'
import { SESSION_SECRET } from '../data/auth/session-store'
import { createServices } from '../data/services'
import { keepHangulWords } from '../domain/text'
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
  test('a list answered across a sign-out and sign-in does not count for the new session, so its first failure says so', async () => {
    let gate: (r: Response) => void = () => {}
    let step = 0
    const { sources, services } = setup(() => {
      step += 1
      if (step === 1) return json(200, { data: [bot()] })
      if (step === 2) return new Promise<Response>((resolve) => (gate = resolve))
      return json(500, { error: { code: 'X', message: 'x' } })
    })
    expect(await sources.bots()).toMatchObject({ loaded: true })
    const late = sources.bots()
    const session = services.sessions.load()
    services.sessions.clear()
    if (session) services.sessions.save(session)
    gate(json(200, { data: [bot()] }))
    await late
    expect(await sources.bots()).toMatchObject({ loaded: false, failed: true })
  })

  test('a sign-out forgets that a list was shown', async () => {
    let up = true
    const { sources, services } = setup(() => (up ? json(200, { data: [bot()] }) : json(500, { error: { code: 'X', message: 'x' } })))
    expect(await sources.bots()).toMatchObject({ loaded: true })
    up = false
    await expect(sources.bots()).rejects.toBeDefined()
    const session = services.sessions.load()
    services.sessions.clear()
    if (session) services.sessions.save(session)
    expect(await sources.bots()).toMatchObject({ loaded: false, failed: true })
  })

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
  test('read all posts the ids it is given and sends nothing when there are none', async () => {
    const some = setup(() => json(200, { data: {} }))
    expect(await some.sources.readAllNotifications('n1,n3')).toMatchObject({ ok: true })
    expect(sent(some.calls)).toEqual(['POST /me/notifications/read'])
    expect(some.calls[0]?.body).toEqual({ ids: ['n1', 'n3'] })
  })
  test('a refused write and a dropped connection both become a reply', async () => {
    const refusing = setup(() => json(409, { error: { code: 'REVISION_CONFLICT', message: 'x' } }))
    expect(await refusing.sources.patchBot('b1', 1, 'true', '')).toMatchObject({ ok: false, code: 'REVISION_CONFLICT', title: '다시 열어 주세요' })
    const offline = setup(() => {
      throw new Error('offline')
    })
    expect(await offline.sources.deleteBot('b1')).toMatchObject({ ok: false, code: 'NETWORK_ERROR', title: '처리하지 못했어요' })
  })
  test('createBotConsented saves the consent, then creates; a consent that fails creates nothing', async () => {
    const ok = setup(() => json(200, { data: bot({ id: 'new1' }) }))
    expect(await ok.sources.createBotConsented('p1', 'sky')).toMatchObject({ ok: true, botId: 'new1' })
    expect(sent(ok.calls)).toEqual(['PUT /me/consents', 'PATCH /me/settings', 'POST /bots'])
    const refused = setup(() => json(500, { error: { code: 'INTERNAL', message: 'x' } }))
    expect(await refused.sources.createBotConsented('p1', 'sky')).toMatchObject({ ok: false, code: 'CONSENT_SAVE_FAILED', botId: '' })
    expect(sent(refused.calls)).toEqual(['PUT /me/consents'])
    // A create that fails after the consent is handed to the form behind the sheet, once.
    const full = setup((req) =>
      req.url.endsWith('/bots') && req.method === 'POST' ? json(403, { error: { code: 'BOT_LIMIT', message: 'x' } }) : json(200, { data: {} }),
    )
    expect(await full.sources.createBotConsented('p1', 'sky')).toMatchObject({ ok: false, code: 'BOT_LIMIT' })
    expect(await full.sources.takeCreateOutcome()).toMatchObject({ ok: false, code: 'BOT_LIMIT' })
    expect(await full.sources.takeCreateOutcome()).toMatchObject({ ok: true, code: '' })
    // A create that finishes after the form was closed and opened again is not shown to the new one.
    const late = setup((req) =>
      req.url.endsWith('/bots') && req.method === 'POST' ? json(403, { error: { code: 'BOT_LIMIT', message: 'x' } }) : json(200, { data: {} }),
    )
    const pending = late.sources.createBotConsented('p1', 'sky')
    await late.sources.newBotOpened()
    await pending
    expect(await late.sources.takeCreateOutcome()).toMatchObject({ ok: true, code: '' })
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
  test('createSchedule sends a weekday only for weekly, keeps the server refusal and answers a network failure as not saved', async () => {
    const ok = setup(() => json(200, { data: {} }))
    await ok.sources.createSchedule('b1', '새 공고', 'WEEKLY', 15, 3)
    expect(ok.calls[0]?.body).toEqual({ prompt: '새 공고', cadence: 'WEEKLY', hour: 15, weekday: 3 })
    const full = setup(() => json(403, { error: { code: 'SCHEDULE_LIMIT', message: 'x', details: { limit: 2 } } }))
    expect(await full.sources.createSchedule('b1', 'x', 'DAILY', 9, 1)).toMatchObject({ ok: false, body: '예약은 2개까지 만들 수 있어요' })
    const offline = setup(() => {
      throw new Error('offline')
    })
    expect(await offline.sources.createSchedule('b1', 'x', 'DAILY', 9, 1)).toMatchObject({ ok: false, code: 'SCHEDULE', body: expect.stringContaining('예약') })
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
      if (url.endsWith('/bots')) return json(200, { data: [bot()] })
      return json(200, {
        data: [{ id: 'p1', company: '토스', title: '서버', deadline: null, careerMin: 0, careerMax: null }],
        page: { nextCursor: null, hasMore: false },
      })
    })
    const found = await sources.botSearch('토스')
    expect(found).toMatchObject({ botTitle: 'Bot 1', messageTitle: '대화 1', empty: false })
    expect(found.messages[0]).toMatchObject({ botId: 'b1', messageId: 'm1', snippet: keepHangulWords('면접') })
    expect(await sources.newSearch('https://x.com/a')).toMatchObject({ isLink: true, linkStatus: 'notAPosting' })
    expect(await sources.newSearch('토스')).toMatchObject({ isLink: false, rows: [{ postingId: 'p1' }] })
    expect(sent(calls).map((c) => c.split('?')[0])).toEqual(['GET /bots/search', 'GET /bots', 'POST /bots/link-preview', 'GET /postings'])
  })

  test('a message hit is done while its Bot is unread, and not once it is read, without the home list read first', async () => {
    let unread = true
    const working = { phase: 'working', since: '2026-12-03T11:59:00', label: '찾는 중' }
    const { sources } = setup(({ url }) => {
      if (url.includes('/bots/search')) {
        return json(200, {
          data: {
            bots: [],
            botTotal: 0,
            messages: [
              {
                bot: { id: 'b1', kind: 'company', displayName: '토스', color: 'violet' },
                messageId: 'm1',
                at: '2026-12-03T11:30:00',
                role: 'ASSISTANT',
                snippet: '마감',
              },
            ],
            messageTotal: 1,
          },
        })
      }
      return json(200, { data: [bot({ unread, activity: working })] })
    })
    expect((await sources.botSearch('마감')).messages).toMatchObject([{ done: true, time: '30분 전', a11y: '토스 Bot, 마감, 30분 전' }])
    unread = false
    expect((await sources.botSearch('마감')).messages).toMatchObject([{ done: false }])
  })
})
