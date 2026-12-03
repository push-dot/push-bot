// iOS gate G1, G2 and G8 (docs/release/ios-gate.md). Build the app with PUSH_BOT_API_ORIGIN=http://127.0.0.1:4799 and every
// request goes to staging unchanged, except a Bot's chat stream: POST bots/:id/messages/stream answers push-be's frames from a
// script (a markdown answer, a few characters every 50 ms), and GET bots/:id/stream?after= serves the rest of that turn. So
// the iOS transport, the resume and the markdown render are checked on real frames while staging's model is down.
// `curl 127.0.0.1:4799/__gate/next/<full|drop|401>` picks what the next send does; each request is logged as one line.
// TEXT replaces the answer, STEP sets the characters per frame (3, as a model's tokens) and TICK_MS the time between frames.
import { randomUUID } from 'node:crypto'

const PORT = Number(process.env.PORT ?? 4799)
const UPSTREAM = process.env.UPSTREAM ?? 'https://push-be-staging.youngjoon568.workers.dev'
const TICK_MS = Number(process.env.TICK_MS ?? 50)
const STEP = Number(process.env.STEP ?? 3)
const FIRST_SEQ = 1000

export const ANSWER = [
  '## 마크다운 확인',
  '',
  '**굵은 글씨**와 `인라인 코드`를 한 줄에 써요. 이 답은 초당 20번 조금씩 늘어나요.',
  '',
  '- 첫째 항목',
  '- 둘째 항목',
  '- 셋째 항목',
  '- 넷째 항목',
  '- 다섯째 항목',
  '',
  '| 항목 | 값 |',
  '|---|---|',
  '| 플랜 | PRO |',
  '| 크레딧 | 120 |',
  '',
  '> 인용 한 줄로 끝나요.',
].join('\n')

const TEXT = process.env.TEXT || ANSWER

type Frame = Record<string, unknown> & { seq: number }
type Mode = 'full' | 'drop' | '401'

/** One turn's frames in push-be's shape: queued, thinking, the answer a few characters at a time, done. */
export const turnFrames = (turn: string, text: string, step = 3): Frame[] => {
  const at = () => new Date().toISOString()
  const since = at()
  const chunks = Array.from({ length: Math.ceil(text.length / step) }, (_, i) => text.slice(i * step, (i + 1) * step))
  const bodies: Record<string, unknown>[] = [
    { type: 'status', text: '대기 중', phase: 'queued', since, ahead: 0 },
    { type: 'status', text: '생각 중', phase: 'thinking', since },
    ...chunks.map((chunk) => ({ type: 'token', text: chunk })),
    { type: 'done' },
  ]
  return bodies.map((body, i) => ({ ...body, seq: FIRST_SEQ + i, at: at(), turn }))
}

const turns = new Map<string, Frame[]>()
let next: Mode = 'full'

const sse = (frames: Frame[], dropAfter: number | null) =>
  new Response(
    new ReadableStream({
      async start(controller) {
        const encoder = new TextEncoder()
        controller.enqueue(encoder.encode('retry: 400\n\n'))
        for (const [i, frame] of frames.entries()) {
          if (dropAfter !== null && i === dropAfter) {
            console.log(`  drop after seq ${frame.seq - 1}`)
            return controller.close()
          }
          controller.enqueue(encoder.encode(`id: ${frame.seq}\ndata: ${JSON.stringify(frame)}\n\n`))
          await Bun.sleep(TICK_MS)
        }
        controller.close()
      },
    }),
    { headers: { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store' } },
  )

const SEND = /^\/api\/v1\/bots\/([^/]+)\/messages\/stream$/
const FOLLOW = /^\/api\/v1\/bots\/([^/]+)\/stream$/

const forward = async (req: Request, url: URL) => {
  const headers = new Headers(req.headers)
  headers.delete('host')
  const body = req.method === 'GET' || req.method === 'HEAD' ? undefined : await req.arrayBuffer()
  const res = await fetch(UPSTREAM + url.pathname + url.search, { method: req.method, headers, body, redirect: 'manual' })
  const out = new Headers(res.headers)
  out.delete('content-encoding')
  out.delete('content-length')
  return new Response(res.body, { status: res.status, headers: out })
}

if (import.meta.main) {
  Bun.serve({
    port: PORT,
    hostname: '127.0.0.1',
    idleTimeout: 0,
    async fetch(req) {
      const url = new URL(req.url)
      const auth = req.headers.get('authorization') ? 'bearer' : 'none'
      const gate = /^\/__gate\/next\/(full|drop|401)$/.exec(url.pathname)
      if (gate?.[1]) {
        next = gate[1] as Mode
        return new Response(`next send: ${next}\n`)
      }
      const send = SEND.exec(url.pathname)
      if (send && req.method === 'POST') {
        const body = await req.text()
        const mode = next
        next = 'full'
        console.log(
          `${new Date().toISOString()} POST ${url.pathname} auth=${auth} type=${req.headers.get('content-type')} mode=${mode} body=${body.slice(0, 120)}`,
        )
        if (mode === '401') return Response.json({ error: { code: 'UNAUTHORIZED', message: 'gate 401' } }, { status: 401 })
        const turn = randomUUID()
        const frames = turnFrames(turn, TEXT, STEP)
        turns.set(turn, frames)
        return sse(frames, mode === 'drop' ? Math.floor(frames.length / 2) : null)
      }
      const follow = FOLLOW.exec(url.pathname)
      if (follow && req.method === 'GET') {
        const after = Number(url.searchParams.get('after') ?? Number.NaN)
        const frames = [...turns.values()].find((list) => list.some((f) => f.seq === after))
        const rest = frames?.filter((f) => f.seq > after) ?? []
        console.log(`${new Date().toISOString()} GET ${url.pathname}${url.search} auth=${auth} -> ${rest.length ? `${rest.length} frames` : '204'}`)
        return rest.length ? sse(rest, null) : new Response(null, { status: 204 })
      }
      const res = await forward(req, url)
      console.log(`${new Date().toISOString()} ${req.method} ${url.pathname}${url.search} auth=${auth} -> ${res.status} (staging)`)
      return res
    },
  })
  console.log(`gate stream proxy on http://127.0.0.1:${PORT} -> ${UPSTREAM}`)
}
