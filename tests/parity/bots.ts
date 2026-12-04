import { createServices } from '../../data/services'
import { createBotSources } from '../../screens/bots/sources'
import { fakeServer, memoryStore } from '../fakes'
import { BASE, errorOf, type Recorded, type Route, routeOf, type Scenario } from './auth'

export const BOTS_NOW = Date.parse('2026-12-03T12:00:00+09:00')

const session = { session: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: BOTS_NOW + 600_000 }) }
const ok = (method: string, path: string, data: unknown, status = 200, extra: Record<string, unknown> = {}): Route => ({
  method,
  path,
  status,
  body: data === undefined ? null : { data, ...extra },
})
const refused = (method: string, path: string, status: number, code: string, message = code): Route => ({
  method,
  path,
  status,
  body: { error: { code, message, details: null } },
})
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
  lastActivityAt: '2026-12-03T11:30:00+09:00',
  lastMessage: { preview: '서류를 봤어요', at: '2026-12-03T11:30:00+09:00', fromBot: true },
  unread: true,
  activity: null,
  outcome: null,
  ...over,
})
const push = bot({ id: 'push', kind: 'push', displayName: 'Push Bot', color: null, postingId: null, unread: false })
const working = bot({
  id: 'b2',
  displayName: '당근',
  companyName: '당근',
  color: 'teal',
  postingId: 'p2',
  activity: { phase: 'working', since: '2026-12-03T11:59:00+09:00', label: '자료를 읽는 중' },
})
const limit = { plan: 'FREE', max: 2, used: 2, table: { FREE: 2, PRO: 10, ULTRA: null } }
const detail = {
  ...bot(),
  posting: { id: 'p1', title: '프론트엔드 개발자', deadline: '2026-12-20', closed: false },
  fit: { score: 82 },
  materialCount: 3,
  allowedSites: [{ id: 's1', host: 'toss.im', allowedAt: '2026-12-02T10:00:00+09:00', kind: 'posting' }],
}
const schedule = {
  id: 'sc1',
  botId: 'b1',
  prompt: '새 공고 알려줘',
  cadence: 'WEEKLY',
  hour: 9,
  weekday: 1,
  enabled: true,
  nextRunAt: '2026-12-07T09:00:00+09:00',
  lastRunAt: null,
  lastError: null,
}
const notification = (id: string, readAt: string | null, kind = 'bot', target = 'b1') => ({
  id,
  type: 'AI_DONE',
  title: '토스 Bot',
  body: `작업 ${id}`,
  target: { kind, id: target },
  readAt,
  createdAt: '2026-12-03T10:00:00+09:00',
})

export const botScenarios: Scenario[] = [
  { name: 'home', secrets: session, routes: [ok('GET', '/bots', [push, bot(), working], 200, { limit })], calls: [{ source: 'bots', args: [] }] },
  { name: 'home-failed', secrets: session, routes: [refused('GET', '/bots', 500, 'X')], calls: [{ source: 'bots', args: [] }] },
  { name: 'home-signed-out-throws', secrets: session, routes: [refused('GET', '/bots', 401, 'UNAUTHORIZED')], calls: [{ source: 'bots', args: [] }] },
  {
    name: 'search',
    secrets: session,
    routes: [
      ok('GET', '/bots/search?q=%ED%86%A0%EC%8A%A4', {
        bots: [{ ...bot(), line: '토스 지원' }],
        botTotal: 1,
        messages: [
          {
            bot: { id: 'b1', kind: 'company', displayName: '토스', color: 'violet' },
            messageId: 'm1',
            at: '2026-12-03T09:00:00+09:00',
            role: 'ASSISTANT',
            snippet: '토스 마감',
          },
        ],
        messageTotal: 4,
      }),
      ok('GET', '/bots', [push, bot()]),
    ],
    calls: [
      { source: 'botSearch', args: [' 토스 '] },
      { source: 'botSearch', args: [''] },
    ],
  },
  {
    name: 'profile-and-schedules',
    secrets: session,
    routes: [
      ok('GET', '/bots/b1', detail),
      ok('GET', '/bots/b1/schedules', [schedule]),
      ok('GET', '/bots/push', { ...push, posting: null, fit: null }),
      ok('GET', '/bots', [push, bot(), working]),
    ],
    calls: [
      { source: 'botProfile', args: ['b1'] },
      { source: 'botProfile', args: ['push'] },
      { source: 'botProfile', args: [''] },
      { source: 'botSchedules', args: ['b1'] },
      { source: 'botLimitTitles', args: ['b1,push,,'] },
    ],
  },
  {
    name: 'new-search',
    secrets: session,
    routes: [
      ok('POST', '/bots/link-preview', {
        status: 'found',
        postingId: 'p9',
        company: '쿠팡',
        title: '백엔드',
        deadline: null,
        careerMin: 3,
        careerMax: null,
        location: '서울',
        host: 'coupang.jobs',
      }),
      ok(
        'GET',
        '/postings?q=%EB%B0%B1%EC%97%94%EB%93%9C&limit=20',
        [{ id: 'p3', company: '네이버', title: '백엔드 개발', deadline: '2026-12-31', careerMin: 0, careerMax: 5 }],
        200,
        { page: { nextCursor: null, hasMore: false } },
      ),
    ],
    calls: [
      { source: 'newSearch', args: ['https://coupang.jobs/p/9'] },
      { source: 'newSearch', args: ['백엔드'] },
      { source: 'newSearch', args: ['  '] },
    ],
  },
  {
    name: 'notifications',
    secrets: session,
    routes: [
      ok(
        'GET',
        '/me/notifications?source=bot&limit=50',
        [notification('n1', null), notification('n2', '2026-12-03T11:00:00+09:00'), notification('n3', null, 'posting', 'p1')],
        200,
        { page: { nextCursor: null, hasMore: false } },
      ),
    ],
    calls: [{ source: 'botNotifications', args: [] }],
  },
  {
    name: 'writes',
    secrets: session,
    routes: [
      ok('PATCH', '/bots/b1', bot({ revision: 4 })),
      ok('DELETE', '/bots/b1', undefined, 204),
      ok('POST', '/bots/b1/read', { readAt: 'x' }),
      ok('DELETE', '/bots/b1/site-grants/toss.im', undefined, 204),
      ok('PATCH', '/bots/b1/schedules/sc1', schedule),
      ok('DELETE', '/bots/b1/schedules/sc1', undefined, 204),
      ok('POST', '/me/notifications/read', {}),
      ok('POST', '/bots/b1/schedules', schedule),
    ],
    calls: [
      { source: 'patchBot', args: ['b1', 3, 'true', ''] },
      { source: 'patchBot', args: ['b1', 3, '', 'sky'] },
      { source: 'deleteBot', args: ['b1'] },
      { source: 'markBotRead', args: ['b1'] },
      { source: 'revokeSite', args: ['b1', 'toss.im'] },
      { source: 'setScheduleEnabled', args: ['b1', 'sc1', false] },
      { source: 'deleteSchedule', args: ['b1', 'sc1'] },
      { source: 'readNotification', args: ['n1'] },
      { source: 'readAllNotifications', args: ['n1,n3'] },
      { source: 'readAllNotifications', args: [''] },
      { source: 'createSchedule', args: ['b1', ' 새 공고 알려줘 ', 'WEEKLY', 9, 1] },
      { source: 'createSchedule', args: ['b1', '   ', 'DAILY', 9, 0] },
    ],
  },
  {
    name: 'refused-writes',
    secrets: session,
    routes: [
      refused('PATCH', '/bots/b1', 409, 'REVISION_CONFLICT', 'x'),
      refused('DELETE', '/bots/push', 403, 'BOT_PROTECTED'),
      refused('POST', '/bots/b1/schedules', 400, 'SCHEDULE_LIMIT'),
    ],
    calls: [
      { source: 'patchBot', args: ['b1', 1, 'true', ''] },
      { source: 'deleteBot', args: ['push'] },
      { source: 'createSchedule', args: ['b1', '알려줘', 'DAILY', 9, 0] },
    ],
  },
  {
    name: 'create',
    secrets: session,
    routes: [ok('POST', '/bots', bot({ id: 'b7' }))],
    calls: [
      { source: 'newBotOpened', args: [] },
      { source: 'createBot', args: ['p1', 'violet'] },
      { source: 'takeCreateOutcome', args: [] },
    ],
  },
  {
    name: 'create-consented-limit',
    secrets: session,
    routes: [ok('PUT', '/me/consents', { referenceData: true }), ok('PATCH', '/me/settings', {}), refused('POST', '/bots', 403, 'BOT_LIMIT_REACHED')],
    calls: [
      { source: 'newBotOpened', args: [] },
      { source: 'createBotConsented', args: ['p1', 'teal'] },
      { source: 'takeCreateOutcome', args: [] },
      { source: 'takeCreateOutcome', args: [] },
    ],
  },
  {
    name: 'create-consent-save-fails',
    secrets: session,
    routes: [refused('PUT', '/me/consents', 500, 'X')],
    calls: [{ source: 'createBotConsented', args: ['p1', 'teal'] }],
  },
]

const offline = (method: string, path: string): Route => ({ method, path, status: 0, body: null, offline: true })

botScenarios.push(
  {
    name: 'sign-out-forgets-revisions',
    secrets: session,
    routes: [ok('PATCH', '/bots/b1', bot({ revision: 9 }))],
    calls: [
      { source: 'patchBot', args: ['b1', 3, 'true', ''] },
      { source: 'patchBot', args: ['b1', 3, 'true', ''] },
      { source: '@clearSession', args: [] },
      { source: 'patchBot', args: ['b1', 3, 'true', ''] },
    ],
  },
  {
    name: 'network-failure-writes',
    secrets: session,
    routes: [offline('PATCH', '/bots/b1'), offline('POST', '/bots/b1/schedules'), offline('POST', '/bots')],
    calls: [
      { source: 'patchBot', args: ['b1', 3, 'true', ''] },
      { source: 'createSchedule', args: ['b1', '알려줘', 'DAILY', 9, 0] },
      { source: 'createBot', args: ['p1', 'teal'] },
    ],
  },
  {
    name: 'consent-settings-fail',
    secrets: session,
    routes: [ok('PUT', '/me/consents', { referenceData: true }), refused('PATCH', '/me/settings', 500, 'X')],
    calls: [{ source: 'createBotConsented', args: ['p1', 'teal'] }],
  },
  {
    name: 'partial-reads',
    secrets: session,
    routes: [
      ok('GET', '/bots/push', { ...push, posting: null, fit: null }),
      refused('GET', '/bots/push/schedules', 500, 'X'),
      refused('GET', '/bots', 500, 'X'),
      refused('GET', '/bots/b9', 500, 'X'),
    ],
    calls: [
      { source: 'botProfile', args: ['push'] },
      { source: 'botLimitTitles', args: ['b9'] },
    ],
  },
  {
    name: 'path-escaping',
    secrets: session,
    routes: [
      ok('GET', '/bots/a%20b%2Fc', { ...detail, id: 'a b/c' }),
      ok('GET', '/bots/a%20b%2Fc/schedules', []),
      ok('DELETE', '/bots/b1/site-grants/x%2Fy%3Fz', undefined, 204),
      ok('DELETE', '/bots/b1/schedules/s%2F1', undefined, 204),
    ],
    calls: [
      { source: 'botProfile', args: ['a b/c'] },
      { source: 'revokeSite', args: ['b1', 'x/y?z'] },
      { source: 'deleteSchedule', args: ['b1', 's/1'] },
    ],
  },
)

export const recordBots = async (scenario: Scenario): Promise<Recorded> => {
  const store = memoryStore(scenario.secrets)
  const server = fakeServer(routeOf(scenario.routes))
  const services = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => BOTS_NOW, uuid: () => 'key' })
  const sources = createBotSources(services, () => new Date(BOTS_NOW)) as unknown as Record<string, (...args: unknown[]) => Promise<unknown>>
  const answers: unknown[] = []
  for (const call of scenario.calls) {
    if (call.source === '@clearSession') services.sessions.clear()
    else answers.push(await Promise.resolve(sources[call.source]?.(...call.args)).catch(errorOf))
  }
  return {
    ...scenario,
    requests: server.calls.map((c) => ({
      method: c.method,
      path: c.url.replace(BASE, ''),
      authorization: c.headers.Authorization ?? null,
      body: c.body ?? null,
    })),
    answers,
    secretsAfter: Object.fromEntries([...store.values.entries()].sort()),
  }
}
