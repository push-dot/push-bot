// Serves push-be's gateway and core on one local port against a migrated local Postgres, for scripts/smoke/smoke-local.ts.
// Every statement runs on the real schema; only the SMS sender is a recorder (GET /__smoke/sms?phone= reads the last code)
// and the AI origin is rewritten from the https origin the gateway requires to the local uvicorn. See README "로컬 스모크".
import { resolve } from 'node:path'

const PUSH_BE = resolve(process.env.PUSH_BE ?? '../push-be')
const PG_URL = process.env.PG_URL ?? 'postgres://push@127.0.0.1:5488/push'
const PORT = Number(process.env.PORT ?? 8787)
const AI_LOCAL = process.env.AI_LOCAL ?? 'http://127.0.0.1:8080'
const AI_ORIGIN = 'https://ai.local'
// Local-only values; the uvicorn started per README uses the same ones.
const AI_SHARED_SECRET = 'local-smoke-secret'
const INTERNAL_API_SECRET = 'local-smoke-internal'

type Rows = { rows: Record<string, unknown>[]; rowCount: number }
type Pg = { query: (text: string, params?: unknown[]) => Promise<Rows>; transaction?: unknown }
type Handle = (request: Request, env: Record<string, unknown>, deps: Record<string, unknown>) => Promise<Response>

const { livePg } = (await import(`${PUSH_BE}/services/core-api/test/parity/pg.ts`)) as { livePg: (url: string, max?: number) => Promise<Pg> }
const core = (await import(`${PUSH_BE}/services/core-api/src/handler.ts`)) as { handle: Handle }
const gateway = (await import(`${PUSH_BE}/services/gateway/src/handler.ts`)) as { handle: Handle }

const pg = await livePg(PG_URL, 20)
const codes = new Map<string, string>()

// A bot is made for a posting, and nothing else in a fresh database makes one: seed one open posting once.
const SEED_COMPANY = '00000000-0000-4000-8000-00000000c0de'
const SEED_POSTING = '00000000-0000-4000-8000-00000000b0b0'
await pg.query("INSERT INTO companies (id, name) VALUES ($1::uuid, '스모크 주식회사') ON CONFLICT (id) DO NOTHING", [SEED_COMPANY])
await pg.query(
  `INSERT INTO job_postings (id, company_id, company, title, job_category, career_min, location, employment_type, description, status)
   VALUES ($1::uuid, $2::uuid, '스모크 주식회사', '스모크 백엔드 개발자', 'dev', 0, 'Seoul', 'full_time', 'smoke posting', 'OPEN')
   ON CONFLICT (id) DO NOTHING`,
  [SEED_POSTING, SEED_COMPANY],
)

const toLocalAi: typeof fetch = Object.assign(
  (input: RequestInfo | URL, init?: RequestInit) => {
    const url = input instanceof Request ? input.url : String(input)
    if (!url.startsWith(AI_ORIGIN)) return fetch(input, init)
    const local = AI_LOCAL + url.slice(AI_ORIGIN.length)
    return input instanceof Request ? fetch(new Request(local, input), init) : fetch(local, init)
  },
  { preconnect: fetch.preconnect },
)

const coreEnv = {
  APP_ENV: 'development',
  AI_ORIGIN,
  AI_SHARED_SECRET,
  INTERNAL_API_SECRET,
  QUEUE_BACKEND: 'postgres',
  BOT_STAFF_PHONES: process.env.BOT_STAFF_PHONES ?? '',
  // wrangler.jsonc's store values (push-be #489) with payments open, so POST billing/iap/verify reaches the App Store
  // check. No App Store key is set: a signedTransaction fails its signature before any call to Apple.
  PAYMENTS_ENABLED: '1',
  APPLE_BUNDLE_ID: 'app.push.mobile',
  APPLE_BOT_BUNDLE_ID: 'app.push.bot',
  IAP_PRODUCT_PRO: 'push.pro.monthly',
  IAP_PRODUCT_ULTRA: 'push.ultra.monthly',
  IAP_PRODUCT_TOPUP: 'push.credits.topup',
  IAP_BOT_PRODUCT_PRO: 'push.bot.pro.monthly',
  IAP_BOT_PRODUCT_ULTRA: 'push.bot.ultra.monthly',
  IAP_BOT_PRODUCT_TOPUP: 'push.bot.credits.topup',
}
const coreDeps = {
  query: pg.query,
  transaction: pg.transaction,
  fetch: toLocalAi,
  sms: {
    send: async (phone: string, code: string) => {
      codes.set(phone, code)
    },
  },
}
const gatewayEnv = {
  APP_ENV: 'development',
  AI_ORIGIN,
  AI_SHARED_SECRET,
  INTERNAL_API_SECRET,
  CORE: { fetch: (request: Request) => core.handle(request, coreEnv, coreDeps) },
}
const gatewayDeps = {
  query: async (text: string, params: unknown[]) => (await pg.query(text, params)).rows,
  fetch: toLocalAi,
}

Bun.serve({
  port: PORT,
  hostname: '127.0.0.1',
  idleTimeout: 0,
  fetch: (request) => {
    const url = new URL(request.url)
    if (url.pathname === '/__smoke/sms') {
      const code = codes.get(url.searchParams.get('phone') ?? '')
      return code ? Response.json({ code }) : new Response('no code', { status: 404 })
    }
    return gateway.handle(request, gatewayEnv, gatewayDeps)
  },
})
console.log(`push-be (gateway + core) on http://127.0.0.1:${PORT}, db ${PG_URL}, ai ${AI_LOCAL}, push-be ${PUSH_BE}`)
