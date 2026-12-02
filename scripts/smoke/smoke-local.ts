// Calls push-bot's real data layer against a local push-be (scripts/smoke/push-be-local.ts) in the order a person uses the
// app, and lists every request push-be refused or answered in a shape push-bot does not read. README "로컬 스모크".
// Exits 1 when any step failed. The chat stream runs through Exact's `fetch` mapper in the app; here the same request
// (sendRequest/followRequest) goes through plain fetch and its frames through domain/chat parseData.

import { createAuthApi } from '../../data/api/auth'
import { cancelRun, clearChat, fetchTranscript, findInChat, followRequest, sendRequest } from '../../data/api/chat'
import type { ExactInit } from '../../data/api/client'
import { createDocsApi } from '../../data/api/docs'
import { createMaterialsApi } from '../../data/api/materials'
import { createQuickStartApi } from '../../data/api/quick-start'
import { createApplicationsFeed } from '../../data/applications-feed'
import { createMaterialsFeed } from '../../data/materials-feed'
import { loadMentionGroups } from '../../data/quick-start'
import { createServices } from '../../data/services'
import { parseData, restoreTurns } from '../../domain/chat'
import { DomainError } from '../../domain/errors'
import { memoryStore } from '../../tests/fakes'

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

const store = memoryStore()
const services = createServices({ store, baseUrl: `${ORIGIN}/api/v1`, fetch: realFetch, now: () => Date.now() })
const { api, entry, bots, me } = services
const materials = createMaterialsApi(api)
const docs = createDocsApi(api)
const quick = createQuickStartApi(api)

type Failure = { step: string; where: string; why: string; exchange?: Exchange }
const failures: Failure[] = []
let passed = 0

const check = (ok: boolean, why: string) => {
  if (!ok) throw new Error(why)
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
await step('access before sign-in is the phone step', 'data/entry.ts:84', async () => {
  const access = await entry.access()
  check(access.kind === 'signedOut' && access.step === 'phone', `got ${JSON.stringify(access)}`)
})
await step('POST auth/phone/send', 'data/entry.ts:96', async () => {
  const reply = await entry.sendCode(PHONE)
  check(reply.ok, `${reply.kind}: ${reply.message}`)
})
await step('POST auth/phone/verify', 'data/entry.ts:104', async () => {
  const reply = await entry.verifyCode(PHONE, await smsCode())
  check(reply.ok, `${reply.kind}: ${reply.message}`)
  check(services.sessions.load() !== null, 'no session saved')
})

// 약관
await step('GET me/consents asks for terms', 'data/entry.ts:88', async () => {
  const access = await entry.access()
  check(access.kind === 'signedOut' && access.step === 'terms', `got ${JSON.stringify(access)}`)
})
await step('PUT me/consents/terms', 'data/api/auth.ts:20', async () => {
  const reply = await entry.agreeTerms(false)
  check(reply.ok, reply.message)
})
await step('PUT me/consents + PATCH me/settings (reference data)', 'data/api/auth.ts:15', () => createAuthApi(api).grantReference())

// 입장
await step('GET/POST me/bot-access admits', 'data/entry.ts:70', async () => {
  const access = await entry.access()
  check(access.kind === 'admitted', `got ${JSON.stringify(access)}`)
})

// Bot
await step('GET bots', 'data/api/bots.ts:7', async () => check(Array.isArray((await bots.list()).data), 'data is not a list'))
await step('GET postings?q=', 'data/api/bots.ts:21', async () => check(Array.isArray((await bots.searchPostings('스모크', 10)).data), 'data is not a list'))
const bot = await step('POST bots', 'data/api/bots.ts:11', async () => {
  const made = await bots.create({ postingId: SEED_POSTING })
  check(typeof made.id === 'string', `no id in ${JSON.stringify(made)}`)
  return made
})
const botId = bot?.id ?? ''
if (bot) {
  const detail = await step('GET bots/:id', 'data/api/bots.ts:9', () => bots.get(botId))
  await step('PATCH bots/:id', 'data/api/bots.ts:12', () => bots.update(botId, { expectedRevision: detail?.revision ?? 0, displayName: '스모크 봇' }))
  await step('POST bots/:id/read', 'data/api/bots.ts:14', () => bots.markRead(botId))
  await step('GET bots/:id/schedules', 'data/api/bots.ts:17', () => bots.schedules(botId))
  const schedule = await step('POST bots/:id/schedules', 'data/api/bots.ts:18', () =>
    bots.createSchedule(botId, { prompt: '새 공고 알려줘', cadence: 'DAILY', hour: 9 }),
  )
  if (schedule) {
    await step('PATCH bots/:id/schedules/:id', 'data/api/bots.ts:19', () => bots.updateSchedule(botId, schedule.id, { enabled: false }))
    await step('DELETE bots/:id/schedules/:id', 'data/api/bots.ts:20', () => bots.removeSchedule(botId, schedule.id))
  }
  await step('GET bots/search', 'data/api/bots.ts:8', () => bots.search('스모크'))
  await step('GET me/notifications?source=bot', 'data/api/bots.ts:23', () => bots.notifications(20))
  await step('POST me/notifications/read', 'data/api/bots.ts:24', () => bots.readNotifications([]))

  // 대화
  await step('GET bots/:id/transcript', 'data/api/chat.ts:13', async () => {
    const page = await fetchTranscript(api, botId, null)
    check(Array.isArray(page.data) && typeof page.page === 'object', `shape ${JSON.stringify(page).slice(0, 200)}`)
  })
  await step('POST bots/:id/messages/stream (SSE)', 'data/api/chat.ts:31', async () => {
    const req = sendRequest(api, botId, { text: '안녕하세요' }, await api.freshToken())
    const { frames, refused, raw } = await readStream(req.url, req.init)
    console.log(`      frames: ${frames.map((f) => f.type).join(', ') || `(none) raw: ${JSON.stringify(raw.slice(0, 300))}`}`)
    check(refused.length === 0, `parseData refused ${refused.length} frame(s): ${refused[0]}`)
    check(frames.length > 0, 'no frames before the wait ran out')
  })
  await step('GET bots/:id/stream?after= (follow)', 'data/api/chat.ts:36', async () => {
    const req = followRequest(api, botId, 0, await api.freshToken())
    const { status, refused } = await readStream(req.url, req.init)
    check(refused.length === 0, `parseData refused ${refused.length} frame(s): ${refused[0]}`)
    console.log(`      status ${status}`)
  })
  await step('GET bots/:id/transcript after the run', 'domain/chat/transcript.ts:30', async () => {
    const page = await fetchTranscript(api, botId, null)
    const state = restoreTurns(page.data, page.live)
    check(page.data.length > 0 && state.items.length > 0, `turns ${page.data.length}, items ${state.items.length}`)
  })
  // Nothing runs by now: push-bot reads the 409 as stopped (data/chat-session.ts:353).
  await step('POST bots/:id/stream/cancel', 'data/api/chat.ts:21', async () => {
    try {
      await cancelRun(api, botId)
    } catch (error) {
      if (!(error instanceof DomainError && error.failure.kind === 'conflict')) throw error
    }
  })
  await step('GET bots/:id/transcript/matches', 'data/api/chat.ts:17', () => findInChat(api, botId, '안녕'))
  await step('DELETE bots/:id/transcript', 'data/api/chat.ts:19', () => clearChat(api, botId))
}

// 자료함
await step('GET materials', 'data/api/materials.ts:14', () => materials.list({ tab: 'all' }))
await step('POST me/links', 'data/api/materials.ts:20', () => materials.addLink({ url: 'https://example.com/portfolio' }))
await step('GET materials?tab=link (feed view)', 'data/materials-feed.ts:23', async () => {
  const view = await createMaterialsFeed(materials, () => new Date()).load('link', '', 1)
  check(JSON.stringify(view).includes('example.com'), `the saved link is not in ${JSON.stringify(view).slice(0, 300)}`)
})
await step('DELETE + POST materials/link/:id/restore', 'data/api/materials.ts:17', async () => {
  const link = (await materials.list({ tab: 'link' })).sections[0]?.items[0]
  check(link !== undefined, 'no saved link to delete')
  if (!link) return
  await materials.remove('link', link.id)
  await materials.restore('link', link.id)
})
await step('@ mention groups (bookmarks, sources, links)', 'data/quick-start.ts:146', async () => {
  const groups = await loadMentionGroups(quick, Date.now())
  check(JSON.stringify(groups).includes('example.com'), `the saved link is not in ${JSON.stringify(groups).slice(0, 300)}`)
})
await step('GET sources?kind=UPLOAD', 'data/api/quick-start.ts:27', () => quick.documents())
await step('GET me/links', 'data/api/quick-start.ts:28', () => quick.links())
await step('GET me/bookmarks', 'data/api/quick-start.ts:18', () => quick.bookmarks())
await step('GET documents?kind=HUB_PROFILE', 'data/api/quick-start.ts:29', () => quick.hubDocumentId())
await step('GET me/profile (docs)', 'data/api/docs.ts:34', () => docs.me())

// 지원함
await step('GET applications?applied=true (feed view)', 'data/applications-feed.ts:37', () => createApplicationsFeed(api).load(1))
await step('GET me/offers', 'data/api/quick-start.ts:20', () => quick.offers())

// 나
await step('GET me/profile', 'data/api/me.ts:62', () => me.profile())
await step('PATCH me/profile', 'data/api/me.ts:63', () => me.updateProfile({ headline: '스모크 테스트' }))
await step('GET me/settings', 'data/api/me.ts:65', () => me.settings())
await step('PATCH me/settings', 'data/api/me.ts:66', () => me.updateSettings({ notifyAiDone: false }))
await step('GET me/consents', 'data/api/me.ts:67', () => me.consents())
await step('PUT me/consents/terms (marketing)', 'data/api/me.ts:69', () => me.updateMarketing(true))
await step('GET me/memories', 'data/api/me.ts:70', async () => check(Array.isArray(await me.memories()), 'not a list'))
await step('DELETE me/memories', 'data/api/me.ts:73', () => me.clearMemories())
await step('GET billing', 'data/api/me.ts:61', () => me.billing())
await step('GET me/contact', 'data/api/me.ts:52', async () => check((await me.phone()) !== '', 'no phone'))
await step('GET me/bot-access/invites', 'data/api/me.ts:75', () => me.invites())
await step('POST me/bot-access/invites', 'data/api/me.ts:76', async () => {
  const invite = await me.createInvite()
  check(/^pushbot:\/\/invite\//.test(invite.url), `url ${invite.url}`)
})

if (bot) await step('DELETE bots/:id', 'data/api/bots.ts:13', () => bots.remove(botId))

// 로그아웃
await step('POST auth/logout', 'data/api/me.ts:89', () => me.logout())
await step('access after logout is the phone step', 'data/entry.ts:84', async () => {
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
