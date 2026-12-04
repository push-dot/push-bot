import { expect, mock, test } from 'bun:test'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createServices, type Services } from '../../data/services'
import { fakeServer, memoryFs, memoryStore } from '../fakes'
import { BASE, errorOf, type Recorded, type Route, routeOf, type Scenario } from './auth'

const NOW = Date.parse('2026-12-03T12:00:00+09:00')
const FIXTURE = resolve(import.meta.dir, '../../data/src/me/fixtures/parity.json')

let current: Services | null = null
mock.module('../../data/runtime', () => ({ servicesFor: () => current, API_ORIGIN: 'https://api.test', API_BASE_URL: BASE }))
mock.module('@exact/purchases', () => ({
  purchasesStatus: async () => ({ available: false, canMakePayments: false, store: 'none', storefront: null, apple: null, android: null }),
  listPurchases: async () => [],
  unfinishedPurchases: async () => [],
  acknowledge: async () => {},
  consume: async () => {},
}))

const session = { session: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) }
const ok = (method: string, path: string, data: unknown, status = 200): Route => ({ method, path, status, body: data === undefined ? null : { data } })
const refused = (method: string, path: string, status: number, code: string, message = code): Route => ({
  method,
  path,
  status,
  body: { error: { code, message, details: null } },
})
const profile = {
  userId: 'U1',
  displayName: '김푸시',
  avatarUrl: null,
  headline: '백엔드 개발자',
  tenureYears: 3,
  intro: '안녕하세요',
  careers: [
    { company: '푸시', role: '개발자', startedOn: '2020-03-01', endedOn: null, description: '' },
    { company: '이전', role: '인턴', startedOn: '2019-01-01', endedOn: '2019-12-01', description: '배움' },
  ],
  skills: ['Go', 'Rust'],
}
const billing = {
  plan: 'PRO',
  monthlyMicroCredits: 9000000,
  spentMicroCredits: 3780000,
  creditsRefillAt: '2026-12-05T00:00:00+09:00',
  paymentsEnabled: true,
  usageByBot: [{ id: 'b1', name: '토스', usedMicroCredits: 1200000 }],
  source: 'APP_STORE',
  sourceBundleId: 'app.push.bot',
}
const settings = {
  notifyDeadline: true,
  notifyOffer: false,
  notifyComment: true,
  notifyAiDone: true,
  notifyApplicationStage: false,
  defaultTone: 'friendly',
  aiAccessMode: 'AUTO',
  allowAiReadMyFiles: true,
  profilePublic: true,
  locale: 'en',
}
const memories = [
  { id: 'm1', text: '서울 근무', createdAt: '2026-12-03T00:00:00Z', updatedAt: '2026-12-03T11:30:00+09:00' },
  { id: 'm2', text: '스타트업', createdAt: '2026-12-01T00:00:00Z', updatedAt: '2026-12-01T09:00:00+09:00' },
]
const consent = {
  referenceData: true,
  updatedAt: null,
  terms: { version: '1.0', age14At: 'x', serviceTermsAt: 'x', privacyAt: 'x', marketing: false, marketingAt: null },
}

export const meScenarios: Scenario[] = [
  {
    name: 'purchases-on-a-host-without-a-store',
    secrets: session,
    routes: [ok('POST', '/billing/iap/verify', { plan: 'ULTRA', periodEndsAt: null }), ok('GET', '/billing', { ...billing, plan: 'ULTRA' })],
    calls: [
      { source: 'meFakeBuy', args: ['push.bot.ultra.monthly'] },
      { source: 'meSettle', args: [false, 'push.bot.ultra.monthly', 'PRO'] },
      { source: 'meRecover', args: [] },
      { source: 'meFakeBuy', args: ['push.bot.credits.topup'] },
      { source: 'meSettle', args: [false, 'push.bot.credits.topup', 'ULTRA'] },
      { source: 'meSettle', args: [true, '', 'ULTRA'] },
    ],
  },
  {
    name: 'home',
    secrets: session,
    routes: [ok('GET', '/me/profile', profile), ok('GET', '/billing', billing), ok('GET', '/me/settings', settings), ok('GET', '/me/memories', memories)],
    calls: [
      { source: 'meHome', args: [] },
      { source: 'meAccount', args: [] },
    ],
  },
  {
    name: 'home-partial-and-down',
    secrets: session,
    routes: [
      ok('GET', '/me/profile', profile),
      refused('GET', '/billing', 503, 'DOWN'),
      ok('GET', '/me/settings', settings),
      refused('GET', '/me/memories', 500, 'X'),
    ],
    calls: [{ source: 'meHome', args: [] }],
  },
  {
    name: 'home-unavailable',
    secrets: session,
    routes: [],
    calls: [
      { source: 'meHome', args: [] },
      { source: 'meAccount', args: [] },
    ],
  },
  {
    name: 'billing-and-plans',
    secrets: session,
    routes: [ok('GET', '/billing', billing)],
    calls: [
      { source: 'meBilling', args: [] },
      { source: 'mePlans', args: [] },
    ],
  },
  {
    name: 'memories',
    secrets: session,
    routes: [
      ok('GET', '/me/memories', memories),
      ok('PATCH', '/me/memories/m1', memories[0]),
      ok('DELETE', '/me/memories/m%2F2', undefined, 204),
      refused('DELETE', '/me/memories', 500, 'X'),
    ],
    calls: [
      { source: 'meMemories', args: [] },
      { source: 'meEditMemory', args: ['m1', '부산'] },
      { source: 'meRemoveMemory', args: ['m/2'] },
      { source: 'meClearMemories', args: [] },
    ],
  },
  {
    name: 'profile',
    secrets: session,
    routes: [ok('GET', '/me/profile', profile), ok('PATCH', '/me/profile', profile)],
    calls: [
      { source: 'meProfile', args: [] },
      { source: 'meSaveProfile', args: ['basic', '이푸시', '프론트', '5', '', ''] },
      { source: 'meSaveProfile', args: ['basic', '이푸시', '프론트', '', '', ''] },
      { source: 'meSaveProfile', args: ['basic', '이푸시', '프론트', '25', '', ''] },
      { source: 'meSaveProfile', args: ['intro', '', '', '', '새 소개', ''] },
      { source: 'meSaveProfile', args: ['skills', '', '', '', '', 'Go, Rust,  , TS'] },
    ],
  },
  {
    name: 'invites',
    secrets: session,
    routes: [
      ok('GET', '/me/bot-access', { status: 'ADMITTED', invitesLeft: 5 }),
      ok('GET', '/me/bot-access/invites', [
        { code: 'A', url: 'pushbot://invite/A', createdAt: 'x', usedAt: null },
        { code: 'B', url: 'u', createdAt: 'x', usedAt: 'y' },
      ]),
      refused('POST', '/me/bot-access/invites', 409, 'INVITE_LIMIT'),
    ],
    calls: [
      { source: 'meInvites', args: [] },
      { source: 'meCreateInvite', args: [] },
    ],
  },
  {
    name: 'invites-waiting',
    secrets: session,
    routes: [
      ok('GET', '/me/bot-access', { status: 'WAITLISTED', invitesLeft: 0 }),
      ok('POST', '/me/bot-access/invites', { code: 'C', url: 'pushbot://invite/C', createdAt: 'x', usedAt: null }),
    ],
    calls: [
      { source: 'meInvites', args: [] },
      { source: 'meCreateInvite', args: [] },
    ],
  },
  {
    name: 'settings',
    secrets: session,
    routes: [
      ok('GET', '/me/settings', settings),
      ok('GET', '/me/consents', consent),
      ok('GET', '/me/profile', profile),
      ok('PUT', '/me/consents', consent),
      ok('PUT', '/me/consents/terms', { ...consent, terms: { ...consent.terms, marketing: true, marketingAt: '2026-11-09T10:00:00+09:00' } }),
      refused('PATCH', '/me/settings', 500, 'X'),
    ],
    calls: [
      { source: 'meSettings', args: [] },
      { source: 'meSetReference', args: [false] },
      { source: 'meSetMarketing', args: [true] },
      { source: 'meSetNotify', args: ['notifyOffer', true] },
      { source: 'meSetTalk', args: ['defaultTone', 'concise'] },
    ],
  },
  {
    name: 'phone-and-delete',
    secrets: { ...session, invite: 'ABCD1234', 'push-token': 'tok' },
    routes: [
      ok('GET', '/me/contact', { phone: '010-1234-5678' }),
      ok('POST', '/auth/phone/send', { cooldownSeconds: 60, expiresAt: 'x' }),
      ok('POST', '/auth/phone/verify', { accessToken: 'A2', refreshToken: 'R2', expiresIn: 900 }),
      ok('DELETE', '/me', undefined, 204),
    ],
    calls: [
      { source: 'meSendCode', args: [] },
      { source: 'meDeleteAccount', args: ['123456'] },
    ],
  },
  {
    name: 'delete-wrong-code-and-no-phone',
    secrets: session,
    routes: [ok('GET', '/me/contact', { phone: '010-1234-5678' }), refused('POST', '/auth/phone/verify', 400, 'PHONE_CODE_INVALID')],
    calls: [{ source: 'meDeleteAccount', args: ['000000'] }],
  },
  {
    name: 'logout',
    secrets: { ...session, 'push-token': 'tok' },
    routes: [ok('DELETE', '/me/devices/tok', undefined, 204), ok('POST', '/auth/logout', undefined, 204)],
    calls: [{ source: 'meLogout', args: [] }],
  },
]

const record = async (scenario: Scenario): Promise<Recorded> => {
  const store = memoryStore(scenario.secrets)
  const server = fakeServer(routeOf(scenario.routes))
  current = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW, uuid: () => 'key' })
  const { meSources } = (await import('../../screens/me/sources')) as unknown as { meSources: Record<string, (...a: unknown[]) => Promise<unknown>> }
  const fs = memoryFs()
  const answers: unknown[] = []
  for (const call of scenario.calls) answers.push(await Promise.resolve(meSources[call.source]?.(call.args, store, { fs })).catch(errorOf))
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

test('the me parity fixture is what the TypeScript me sources answer now (PARITY_RECORD=1 rewrites it)', async () => {
  const zone = process.env.TZ
  process.env.TZ = 'Asia/Seoul'
  const realNow = Date.now
  Date.now = () => NOW
  try {
    const recorded = JSON.parse(
      JSON.stringify(
        await Promise.all(meScenarios.map(async (s) => s)).then(async (all) => {
          const out = []
          for (const s of all) out.push(await record(s))
          return out
        }),
      ),
    )
    if (process.env.PARITY_RECORD === '1') writeFileSync(FIXTURE, `${JSON.stringify(recorded, null, 1)}\n`)
    expect(JSON.parse(readFileSync(FIXTURE, 'utf8'))).toEqual(recorded)
  } finally {
    Date.now = realNow
    if (zone === undefined) delete process.env.TZ
    else process.env.TZ = zone
  }
})
