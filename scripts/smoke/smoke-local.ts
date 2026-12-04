// Calls push-bot's real data layer against a local push-be (scripts/smoke/push-be-local.ts) in the order a person uses the
// app, and lists every request push-be refused or answered in a shape push-bot does not read. README "로컬 스모크".
// Exits 1 when any step failed. The chat stream runs through Exact's `fetch` mapper in the app; here the same request
// (sendRequest/followRequest) goes through plain fetch and its frames through domain/chat parseData.

import { existsSync, readFileSync } from 'node:fs'
import { createAuthApi } from '../../data/api/auth'
import { cancelRun, clearChat, fetchTranscript, findInChat, followRequest, sendRequest } from '../../data/api/chat'
import type { ExactInit } from '../../data/api/client'
import { createDocsApi } from '../../data/api/docs'
import { createMaterialsApi } from '../../data/api/materials'
import { createQuickStartApi } from '../../data/api/quick-start'
import { createApplicationsFeed } from '../../data/applications-feed'
import { createMaterialsFeed } from '../../data/materials-feed'
import { createFakeStore, createSettler } from '../../data/purchases'
import { loadMentionGroups } from '../../data/quick-start'
import { createServices } from '../../data/services'
import { BILLING_COPY, PRODUCTS, planView } from '../../domain/billing'
import { parseData, restoreTurns } from '../../domain/chat'
import { DomainError } from '../../domain/errors'
import { memoryStore } from '../../tests/fakes'

if (!existsSync('.exact/checkout/packages/clipboard')) {
  console.error('The Exact checkout is missing. Run `bun run setup`.')
  process.exit(1)
}

const ORIGIN = process.env.PUSH_BOT_API_ORIGIN ?? 'http://127.0.0.1:8787'
const PHONE = process.env.SMOKE_PHONE ?? `+8210${String(Date.now()).slice(-8)}`
const SEED_POSTING = '00000000-0000-4000-8000-00000000b0b0'
const STREAM_WAIT_MS = Number(process.env.SMOKE_STREAM_MS ?? 15_000)

type Exchange = { method: string; url: string; sent: unknown; status: number; received: string }
const exchanges: Exchange[] = []

const realFetch = async (url: string, init: ExactInit) => {
  const res = await fetch(url, init)
  const isStream = res.headers.get('content-type')?.includes('text/event-stream')
  const received = isStream ? '(event stream)' : await res.clone().text()
  const sent = typeof init.body === 'string' ? JSON.parse(init.body) : init.body ? '(bytes)' : undefined
  exchanges.push({ method: init.method ?? 'GET', url: url.replace(`${ORIGIN}/api/v1/`, ''), sent, status: res.status, received: received.slice(0, 400) })
  return res
}

// A device token needs a phone; the Expo exchange is the one step faked, so the device rows are push-be's real ones.
const PUSH_TOKEN = `ExponentPushToken[smoke-${Date.now()}]`
const SUBSCRIPTION = { apple: { deviceToken: 'smoke', appId: 'app.push.bot', installationId: 'smoke' }, android: null }

const store = memoryStore()
const services = createServices({ store, baseUrl: `${ORIGIN}/api/v1`, fetch: realFetch, now: () => Date.now(), exchangePush: async () => PUSH_TOKEN })
const { api, entry, bots, me, push } = services
const materials = createMaterialsApi(api)
const docs = createDocsApi(api)
const quick = createQuickStartApi(api)

type Failure = { step: string; where: string; why: string; exchange?: Exchange }
const failures: Failure[] = []
let passed = 0

const check = (ok: boolean, why: string) => {
  if (!ok) throw new Error(why)
}

// Where a step's request is built in push-bot, as file:line: the first line holding `needle`, so it follows the code.
const at = (file: string, needle: string) => {
  const line = readFileSync(new URL(`../../${file}`, import.meta.url), 'utf8')
    .split('\n')
    .findIndex((text) => text.includes(needle))
  if (line < 0) throw new Error(`${needle} is not in ${file}`)
  return `${file}:${line + 1}`
}

// `where` is the push-bot function that built the request, as file:line.
const step = async <T>(name: string, where: string, run: () => Promise<T>): Promise<T | undefined> => {
  const before = exchanges.length
  try {
    const value = await run()
    passed += 1
    console.log(`ok    ${name}`)
    return value
  } catch (error) {
    const mine = exchanges.slice(before)
    const exchange = mine.find((e) => e.status >= 400) ?? mine.at(-1)
    const why = error instanceof DomainError ? `${error.failure.status} ${error.failure.code}: ${error.failure.message}` : String(error)
    failures.push({ step: name, where, why, exchange })
    console.log(`FAIL  ${name}  (${where})  ${why}`)
    return undefined
  }
}

const smsCode = async () => {
  const res = await fetch(`${ORIGIN}/__smoke/sms?phone=${encodeURIComponent(PHONE)}`)
  check(res.ok, 'push-be-local recorded no code: is this the smoke server?')
  return ((await res.json()) as { code: string }).code
}

// Reads one SSE response to its end (or the wait), returning parsed frames and any frame parseData refused.
const readStream = async (url: string, init: RequestInit) => {
  const res = await realFetch(url, { ...init, signal: AbortSignal.timeout(STREAM_WAIT_MS) })
  if (res.status === 204) return { status: 204, frames: [], refused: [] as string[], raw: '' }
  if (!res.ok || res.body === null) throw new Error(`stream answered ${res.status}: ${await res.text()}`)
  const frames: { type: string }[] = []
  const refused: string[] = []
  const decoder = new TextDecoder()
  let buffer = ''
  let raw = ''
  try {
    for await (const chunk of res.body as unknown as AsyncIterable<Uint8Array>) {
      const text = decoder.decode(chunk, { stream: true })
      buffer += text
      raw += text
      for (let at = buffer.indexOf('\n\n'); at >= 0; at = buffer.indexOf('\n\n')) {
        const block = buffer.slice(0, at)
        buffer = buffer.slice(at + 2)
        const data = block
          .split('\n')
          .filter((line) => line.startsWith('data:'))
          .map((line) => line.slice(5).trimStart())
          .join('\n')
        if (!data) continue
        const frame = parseData(data)
        if (frame === null) continue
        if (frame.type === 'error' && frame.error.code === 'parse') refused.push(data.slice(0, 300))
        frames.push(frame)
        if (frame.type === 'done' || frame.type === 'error') return { status: res.status, frames, refused, raw }
      }
    }
  } catch (error) {
    if (!(error instanceof Error && error.name === 'TimeoutError')) throw error
  }
  return { status: res.status, frames, refused, raw }
}

console.log(`smoke: ${ORIGIN}, phone ${PHONE}\n`)

// 로그인
await step('access before sign-in is the phone step', at('data/entry.ts', 'const access = async'), async () => {
  const access = await entry.access()
  check(access.kind === 'signedOut' && access.step === 'phone', `got ${JSON.stringify(access)}`)
})
await step('POST auth/phone/send', at('data/api/auth.ts', 'sendPhoneCode:'), async () => {
  const reply = await entry.sendCode(PHONE)
  check(reply.ok, `${reply.kind}: ${reply.message}`)
})
await step('POST auth/phone/verify', at('data/api/auth.ts', 'verifyPhoneCode:'), async () => {
  const reply = await entry.verifyCode(PHONE, await smsCode())
  check(reply.ok, `${reply.kind}: ${reply.message}`)
  check(services.sessions.load() !== null, 'no session saved')
})

// 약관
await step('GET me/consents asks for terms', at('data/api/auth.ts', 'consents:'), async () => {
  const access = await entry.access()
  check(access.kind === 'signedOut' && access.step === 'terms', `got ${JSON.stringify(access)}`)
})
await step('PUT me/consents/terms', at('data/api/auth.ts', 'agreeTerms:'), async () => {
  const reply = await entry.agreeTerms(false)
  check(reply.ok, reply.message)
})
await step('PUT me/consents + PATCH me/settings (reference data)', at('data/api/auth.ts', 'grantReference:'), () => createAuthApi(api).grantReference())

// 입장
await step('GET/POST me/bot-access admits', at('data/api/auth.ts', 'applyBotAccess:'), async () => {
  const access = await entry.access()
  check(access.kind === 'admitted', `got ${JSON.stringify(access)}`)
})

// Bot
await step('GET bots', at('data/api/bots.ts', 'list:'), async () => check(Array.isArray((await bots.list()).data), 'data is not a list'))
await step('GET postings?q=', at('data/api/bots.ts', 'searchPostings:'), async () =>
  check(Array.isArray((await bots.searchPostings('스모크', 10)).data), 'data is not a list'),
)
const bot = await step('POST bots', at('data/api/bots.ts', 'create:'), async () => {
  const made = await bots.create({ postingId: SEED_POSTING })
  check(typeof made.id === 'string', `no id in ${JSON.stringify(made)}`)
  return made
})
const botId = bot?.id ?? ''
if (bot) {
  const detail = await step('GET bots/:id', at('data/api/bots.ts', 'get:'), () => bots.get(botId))
  await step('PATCH bots/:id', at('data/api/bots.ts', 'update:'), () =>
    bots.update(botId, { expectedRevision: detail?.revision ?? 0, displayName: '스모크 봇' }),
  )
  await step('POST bots/:id/read', at('data/api/bots.ts', 'markRead:'), () => bots.markRead(botId))
  await step('GET bots/:id/schedules', at('data/api/bots.ts', 'schedules:'), () => bots.schedules(botId))
  const schedule = await step('POST bots/:id/schedules', at('data/api/bots.ts', 'createSchedule:'), () =>
    bots.createSchedule(botId, { prompt: '새 공고 알려줘', cadence: 'DAILY', hour: 9 }),
  )
  if (schedule) {
    await step('PATCH bots/:id/schedules/:id', at('data/api/bots.ts', 'updateSchedule:'), () => bots.updateSchedule(botId, schedule.id, { enabled: false }))
    await step('DELETE bots/:id/schedules/:id', at('data/api/bots.ts', 'removeSchedule:'), () => bots.removeSchedule(botId, schedule.id))
  }
  await step('GET bots/search', at('data/api/bots.ts', 'search:'), () => bots.search('스모크'))
  await step('GET me/notifications?source=bot', at('data/api/bots.ts', 'notifications:'), () => bots.notifications(20))
  await step('POST me/notifications/read', at('data/api/bots.ts', 'readNotifications:'), () => bots.readNotifications([]))

  // 대화
  await step('GET bots/:id/transcript', at('data/api/chat.ts', 'export const fetchTranscript'), async () => {
    const page = await fetchTranscript(api, botId, null)
    check(Array.isArray(page.data) && typeof page.page === 'object', `shape ${JSON.stringify(page).slice(0, 200)}`)
  })
  await step('POST bots/:id/messages/stream (SSE)', at('data/api/chat.ts', 'export const sendRequest'), async () => {
    const req = sendRequest(api, botId, { text: '안녕하세요' }, await api.freshToken(), api.newKey())
    const { frames, refused, raw } = await readStream(req.url, req.init)
    console.log(`      frames: ${frames.map((f) => f.type).join(', ') || `(none) raw: ${JSON.stringify(raw.slice(0, 300))}`}`)
    check(refused.length === 0, `parseData refused ${refused.length} frame(s): ${refused[0]}`)
    check(frames.length > 0, 'no frames before the wait ran out')
  })
  await step('GET bots/:id/stream?after= (follow)', at('data/api/chat.ts', 'export const followRequest'), async () => {
    const req = followRequest(api, botId, 0, await api.freshToken())
    const { status, refused } = await readStream(req.url, req.init)
    check(refused.length === 0, `parseData refused ${refused.length} frame(s): ${refused[0]}`)
    console.log(`      status ${status}`)
  })
  await step('GET bots/:id/transcript after the run', at('domain/chat/transcript.ts', 'export const restoreTurns'), async () => {
    const page = await fetchTranscript(api, botId, null)
    const state = restoreTurns(page.data, page.live)
    check(page.data.length > 0 && state.items.length > 0, `turns ${page.data.length}, items ${state.items.length}`)
  })
  // Nothing runs by now: push-bot reads the 409 as stopped (data/chat-session.ts `stop`).
  await step('POST bots/:id/stream/cancel', at('data/api/chat.ts', 'export const cancelRun'), async () => {
    try {
      await cancelRun(api, botId)
    } catch (error) {
      if (!(error instanceof DomainError && error.failure.kind === 'conflict')) throw error
    }
  })
  await step('GET bots/:id/transcript/matches', at('data/api/chat.ts', 'export const findInChat'), () => findInChat(api, botId, '안녕'))
  await step('DELETE bots/:id/transcript', at('data/api/chat.ts', 'export const clearChat'), () => clearChat(api, botId))
}

// 자료함
await step('GET materials', at('data/api/materials.ts', 'const list ='), () => materials.list({ tab: 'all' }))
await step('POST me/links', at('data/api/materials.ts', 'addLink:'), () => materials.addLink({ url: 'https://example.com/portfolio' }))
await step('GET materials?tab=link (feed view)', at('data/materials-feed.ts', 'const load ='), async () => {
  const view = await createMaterialsFeed(materials, () => new Date()).load('link', '', 1)
  check(JSON.stringify(view).includes('example.com'), `the saved link is not in ${JSON.stringify(view).slice(0, 300)}`)
})
await step('DELETE + POST materials/link/:id/restore', at('data/api/materials.ts', 'restore:'), async () => {
  const link = (await materials.list({ tab: 'link' })).sections[0]?.items[0]
  check(link !== undefined, 'no saved link to delete')
  if (!link) return
  await materials.remove('link', link.id)
  await materials.restore('link', link.id)
})
await step('@ mention groups (bookmarks, sources, links)', at('data/quick-start.ts', 'export const loadMentionGroups'), async () => {
  const groups = await loadMentionGroups(quick, Date.now())
  check(JSON.stringify(groups).includes('example.com'), `the saved link is not in ${JSON.stringify(groups).slice(0, 300)}`)
})
await step('GET sources?kind=UPLOAD', at('data/api/quick-start.ts', 'documents:'), () => quick.documents())
await step('GET me/links', at('data/api/quick-start.ts', 'links:'), () => quick.links())
await step('GET me/bookmarks', at('data/api/quick-start.ts', 'bookmarks:'), () => quick.bookmarks())
await step('GET documents?kind=HUB_PROFILE', at('data/api/quick-start.ts', 'hubDocumentId:'), () => quick.hubDocumentId())
await step('GET me/profile (docs)', at('data/api/docs.ts', 'me: () =>'), () => docs.me())

// 지원함
await step('GET applications?applied=true (feed view)', at('data/applications-feed.ts', 'const load ='), () => createApplicationsFeed(api).load(1))
await step('GET me/offers', at('data/api/quick-start.ts', 'offers:'), () => quick.offers())

// 나
await step('GET me/profile', at('data/api/me.ts', 'profile:'), () => me.profile())
await step('PATCH me/profile', at('data/api/me.ts', 'updateProfile:'), () => me.updateProfile({ headline: '스모크 테스트' }))
await step('GET me/settings', at('data/api/me.ts', 'settings:'), () => me.settings())
await step('PATCH me/settings', at('data/api/me.ts', 'updateSettings:'), () => me.updateSettings({ notifyAiDone: false }))
await step('GET me/consents', at('data/api/me.ts', 'consents:'), () => me.consents())
await step('PUT me/consents/terms (marketing)', at('data/api/me.ts', 'updateMarketing:'), () => me.updateMarketing(true))
await step('GET me/memories', at('data/api/me.ts', 'memories:'), async () => check(Array.isArray(await me.memories()), 'not a list'))
await step('DELETE me/memories', at('data/api/me.ts', 'clearMemories:'), () => me.clearMemories())
await step('GET billing (sourceBundleId, paymentsEnabled)', at('domain/billing.ts', 'export const planView'), async () => {
  const billing = await me.billing()
  check('sourceBundleId' in billing, 'no sourceBundleId: push-be #489 is not in this server')
  check(billing.paymentsEnabled === true, `paymentsEnabled ${billing.paymentsEnabled}`)
  check(planView(billing).footer === 'upgrade', `footer ${planView(billing).footer}`)
})

// 앱 내 구매: without a sandbox App Store transaction push-be can only refuse, so these check the refusals' contract.
await step('POST billing/iap/verify refuses an unsigned transaction', at('data/api/me.ts', 'verifyPurchase:'), async () => {
  const error = await me.verifyPurchase({ platform: 'APP_STORE', productId: PRODUCTS.PRO, signedTransaction: 'not.a.jws' }).then(
    () => null,
    (e: unknown) => e,
  )
  check(error instanceof DomainError, `answered ${JSON.stringify(error)}`)
  const failure = (error as DomainError).failure
  check(failure.status === 400 && failure.code === 'VALIDATION_ERROR', `${failure.status} ${failure.code}`)
})
await step("POST billing/iap/verify refuses another app's product id", at('data/api/me.ts', 'verifyPurchase:'), async () => {
  const error = await me.verifyPurchase({ platform: 'APP_STORE', productId: 'push.bot.unknown', signedTransaction: 'not.a.jws' }).catch((e: unknown) => e)
  check(error instanceof DomainError && error.failure.status === 400 && error.failure.details?.field === 'productId', `got ${String(error)}`)
})
await step('settle: a refused purchase stays unfinished and says it failed', at('data/purchases.ts', 'export const createSettler'), async () => {
  const fake = createFakeStore()
  fake.buy(PRODUCTS.TOPUP)
  const settled = await createSettler(
    me.verifyPurchase,
    async () => false,
    async () => (await me.profile()).userId,
  )(fake.store, false)
  check(!settled.ok && settled.error === BILLING_COPY.failed, JSON.stringify(settled))
  check((await fake.store.unfinished()).length === 1, 'the refused purchase was finished')
})
await step('GET me/contact', at('data/api/me.ts', 'const phone ='), async () => check((await me.phone()) !== '', 'no phone'))
await step('GET me/bot-access/invites', at('data/api/me.ts', 'invites:'), () => me.invites())
await step('POST me/bot-access/invites', at('data/api/me.ts', 'createInvite:'), async () => {
  const invite = await me.createInvite()
  check(/^pushbot:\/\/invite\//.test(invite.url), `url ${invite.url}`)
})

if (bot) await step('DELETE bots/:id', at('data/api/bots.ts', 'remove:'), () => bots.remove(botId))

// 푸시 디바이스
const lastExchange = (method: string, url: string) => [...exchanges].reverse().find((e) => e.method === method && e.url === url)
await step('POST me/devices (app push-bot)', at('data/push-devices.ts', "api.post<unknown>('me/devices'"), async () => {
  check((await push.register(SUBSCRIPTION)).token === PUSH_TOKEN, 'no token registered')
  const device = JSON.parse(lastExchange('POST', 'me/devices')?.received ?? '{}')?.data
  check(device?.app === 'push-bot' && device?.platform === 'ios', `push-be kept ${JSON.stringify(device)}`)
})
await step('DELETE me/devices/:token', at('data/push-devices.ts', 'const release'), async () => {
  check((await push.release()) === PUSH_TOKEN, 'no token released')
  check(lastExchange('DELETE', `me/devices/${encodeURIComponent(PUSH_TOKEN)}`)?.status === 204, 'not removed')
})
await step('POST me/devices again before logout', at('data/push-devices.ts', "api.post<unknown>('me/devices'"), () => push.register(SUBSCRIPTION))

// 로그아웃
await step('POST auth/logout (refresh and push token, app push-bot)', at('data/entry.ts', 'const signOut'), async () => {
  await entry.signOut({ mkdir: async () => {}, rm: async () => {}, readdir: async () => [] })
  check(lastExchange('DELETE', `me/devices/${encodeURIComponent(PUSH_TOKEN)}`)?.status === 204, 'device not removed at logout')
  const sent = lastExchange('POST', 'auth/logout')?.sent as { pushToken?: string; app?: string } | undefined
  check(sent?.pushToken === PUSH_TOKEN && sent?.app === 'push-bot', `logout sent ${JSON.stringify(sent)}`)
})
await step('access after logout is the phone step', at('data/entry.ts', 'const access = async'), async () => {
  const access = await entry.access()
  check(access.kind === 'signedOut' && access.step === 'phone', `got ${JSON.stringify(access)}`)
})

console.log(`\n${passed} passed, ${failures.length} failed`)
for (const f of failures) {
  console.log(`\n- ${f.step} (${f.where})\n  ${f.why}`)
  if (f.exchange) {
    console.log(`  sent:     ${f.exchange.method} ${f.exchange.url} ${f.exchange.sent === undefined ? '' : JSON.stringify(f.exchange.sent)}`)
    console.log(`  received: ${f.exchange.status} ${f.exchange.received}`)
  }
}
process.exit(failures.length ? 1 : 0)
