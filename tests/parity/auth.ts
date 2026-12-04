import { createServices } from '../../data/services'
import { fakeServer, json, memoryFs, memoryStore } from '../fakes'

export const BASE = 'https://api.test/api/v1'
export const NOW = 1_000_000

export type Route = { method: string; path: string; authorization?: string; status: number; body: unknown; offline?: boolean }
type Call = { source: string; args: unknown[] }
export type Scenario = { name: string; secrets: Record<string, string>; routes: Route[]; calls: Call[] }
export type Recorded = Scenario & {
  requests: { method: string; path: string; authorization: string | null; body: unknown }[]
  answers: unknown[]
  secretsAfter: Record<string, string>
}

const session = (access: string, refresh: string) => JSON.stringify({ accessToken: access, refreshToken: refresh, accessExpiresAt: NOW + 600_000 })
const signedIn = { session: session('a', 'r') }
const terms = { version: '1.0', age14At: 'x', serviceTermsAt: 'x', privacyAt: 'x', marketing: false, marketingAt: null }
const ok = (method: string, path: string, data: unknown, status = 200): Route => ({ method, path, status, body: data === undefined ? null : { data } })
const refused = (method: string, path: string, status: number, code: string, message = code, details: unknown = null): Route => ({
  method,
  path,
  status,
  body: { error: { code, message, details } },
})
const apple = (deviceToken: string) => ({ apple: { deviceToken, appId: 'app.push.bot', installationId: 'i1' }, android: null })

export const scenarios: Scenario[] = [
  { name: 'access-signed-out', secrets: {}, routes: [], calls: [{ source: 'access', args: [] }] },
  {
    name: 'access-admitted-then-cached',
    secrets: signedIn,
    routes: [ok('GET', '/me/consents', { referenceData: false, terms }), ok('GET', '/me/bot-access', { status: 'ADMITTED' })],
    calls: [
      { source: 'access', args: [] },
      { source: 'access', args: [] },
    ],
  },
  {
    name: 'access-old-terms',
    secrets: signedIn,
    routes: [ok('GET', '/me/consents', { terms: { ...terms, version: '0.9' } })],
    calls: [{ source: 'access', args: [] }],
  },
  {
    name: 'access-invite-used-then-waitlisted',
    secrets: { ...signedIn, invite: 'ABCD1234' },
    routes: [
      ok('GET', '/me/consents', { terms }),
      ok('GET', '/me/bot-access', { status: 'NONE' }),
      refused('POST', '/me/bot-access/redeem', 409, 'INVITE_USED'),
      ok('POST', '/me/bot-access', { status: 'WAITLISTED' }),
    ],
    calls: [
      { source: 'access', args: [] },
      { source: 'recheck', args: [] },
      { source: 'access', args: [] },
    ],
  },
  {
    name: 'access-refreshes-on-401',
    secrets: signedIn,
    routes: [
      refused('GET', '/me/consents', 401, 'UNAUTHORIZED'),
      ok('POST', '/auth/refresh', { accessToken: 'a2', refreshToken: 'r2', expiresIn: 900 }),
      { ...ok('GET', '/me/consents', { terms }), authorization: 'Bearer a2' },
      ok('GET', '/me/bot-access', { status: 'ADMITTED' }),
    ],
    calls: [{ source: 'access', args: [] }],
  },
  {
    name: 'access-server-down',
    secrets: signedIn,
    routes: [refused('GET', '/me/consents', 503, 'DOWN', 'down')],
    calls: [{ source: 'access', args: [] }],
  },
  {
    name: 'phone-send-and-verify',
    secrets: {},
    routes: [
      ok('POST', '/auth/phone/send', { cooldownSeconds: 60, expiresAt: 'x' }),
      ok('POST', '/auth/phone/verify', { accessToken: 'A', refreshToken: 'R', expiresIn: 900, created: true }),
    ],
    calls: [
      { source: 'sendCode', args: ['+821012345678'] },
      { source: 'verifyCode', args: ['+821012345678', '123456'] },
    ],
  },
  {
    name: 'phone-refusals',
    secrets: {},
    routes: [
      refused('POST', '/auth/phone/send', 429, 'RATE_LIMITED', 'slow down', { retryAfterSec: 30 }),
      refused('POST', '/auth/phone/verify', 400, 'PHONE_CODE_INVALID'),
    ],
    calls: [
      { source: 'sendCode', args: ['+821012345678'] },
      { source: 'verifyCode', args: ['+821012345678', '000000'] },
    ],
  },
  {
    name: 'agree-terms',
    secrets: signedIn,
    routes: [ok('PUT', '/me/consents/terms', { terms })],
    calls: [
      { source: 'agreeTerms', args: [true] },
      { source: 'agreeTerms', args: [false] },
    ],
  },
  {
    name: 'sign-out-with-push-token-and-invite',
    secrets: { ...signedIn, invite: 'ABCD1234', 'push-token': 'tok-1' },
    routes: [ok('DELETE', '/me/devices/tok-1', undefined, 204), ok('POST', '/auth/logout', undefined, 204)],
    calls: [{ source: 'signOut', args: [] }],
  },
  {
    name: 'open-links',
    secrets: {},
    routes: [],
    calls: [
      { source: 'openLink', args: ['pushbot://invite/abcd1234'] },
      { source: 'openLink', args: ['pushbot://bots/b1?at=a1'] },
      { source: 'openLink', args: ['/notification/posting/p1'] },
      { source: 'openLink', args: ['/me/usage'] },
    ],
  },
  {
    name: 'push-register-rotates',
    secrets: { ...signedIn, 'push-token': 'ExponentPushToken[old]' },
    routes: [ok('DELETE', '/me/devices/ExponentPushToken%5Bold%5D', undefined, 204), ok('POST', '/me/devices', {}, 201)],
    calls: [
      { source: 'pushRegister', args: [apple('new')] },
      { source: 'pushRegister', args: [null] },
    ],
  },
]

export const routeOf = (routes: Route[]) => (call: { url: string; method: string; headers: Record<string, string> }) => {
  const path = call.url.replace(BASE, '')
  const route =
    routes.find((r) => r.method === call.method && r.path === path && r.authorization === call.headers.Authorization) ??
    routes.find((r) => r.method === call.method && r.path === path && r.authorization === undefined)
  if (route?.offline) throw new TypeError('offline')
  return route ? json(route.status, route.body ?? undefined) : json(404, { error: { code: 'NOT_FOUND', message: 'NOT_FOUND' } })
}

export const errorOf = (error: unknown) => ({ error: error instanceof Error ? error.message : String(error) })

export const record = async (scenario: Scenario): Promise<Recorded> => {
  const store = memoryStore(scenario.secrets)
  const server = fakeServer(routeOf(scenario.routes))
  const services = createServices({
    store,
    baseUrl: BASE,
    fetch: server.fetch,
    now: () => NOW,
    uuid: () => 'key',
    exchangePush: async (s) => `ExponentPushToken[${s.apple?.deviceToken ?? ''}]`,
  })
  const fs = memoryFs()
  const run = (call: Call): Promise<unknown> | unknown => {
    const [a, b] = call.args as [never, never]
    switch (call.source) {
      case 'access':
        return services.entry.access()
      case 'sendCode':
        return services.entry.sendCode(a)
      case 'verifyCode':
        return services.entry.verifyCode(a, b)
      case 'agreeTerms':
        return services.entry.agreeTerms(a)
      case 'recheck':
        return services.entry.recheck()
      case 'signOut':
        return services.entry.signOut(fs)
      case 'openLink':
        return services.entry.openLink(a)
      case 'pushRegister':
        return services.push.register(a)
      default:
        throw new Error(`no source ${call.source}`)
    }
  }
  const answers: unknown[] = []
  for (const call of scenario.calls) answers.push(await Promise.resolve(run(call)).catch(errorOf))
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
