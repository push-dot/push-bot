import { describe, expect, test } from 'bun:test'
import { A2UI_VERSIONS } from '../domain/a2ui/constants'
import { keepHangulWords, WORD_JOINER } from '../domain/text'
import { rawFixture } from '../tests/a2ui-fixtures'
import { fakeServer, json, memoryStore } from '../tests/fakes'
import { createAttachmentStage } from './attachments'
import { SESSION_SECRET } from './auth/session-store'
import { type ChatView, createChatSessions, WANT_PAGES } from './chat-session'
import { createServices } from './services'
import type { ExactStreamEvent } from './stream/exact-stream'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const AT = '2026-11-25T21:00:00Z'

type Opened = { url: string; method: string; headers: Record<string, string>; body: unknown; push: (e: ExactStreamEvent) => ChatView }

const frame = (body: Record<string, unknown>, seq: number, turn = 'job-1'): ExactStreamEvent => ({
  type: 'message',
  data: JSON.stringify({ ...body, seq, at: AT, turn }),
})
const cut: ExactStreamEvent = { type: 'error', kind: 'Network', message: 'the event stream ended' }

const turn = (id: string, text: string, reply: string, seq = 1) => ({
  id,
  status: 'DONE',
  createdAt: AT,
  user: { messageId: `m-${id}`, text, attachments: [] },
  answer: null,
  events: [{ type: 'token', text: reply, seq, at: AT }],
  assistant: { messageId: `a-${id}`, text: reply, sources: [] },
})

const page = (data: unknown[], nextCursor: string | null = null, live: unknown = null) =>
  json(200, { data, page: { nextCursor, hasMore: nextCursor !== null }, live })

const setup = (route: Parameters<typeof fakeServer>[0], upload?: Parameters<typeof createChatSessions>[0]['upload']) => {
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 'old', refreshToken: 'r1', accessExpiresAt: NOW + 600_000 }) })
  const server = fakeServer(route)
  let keys = 0
  const { api } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW, uuid: () => `key-${++keys}` })
  const streams: Opened[] = []
  const streamFetch = async (url: string, init: RequestInit & { exactStream: (e: ExactStreamEvent) => ChatView }) => {
    const headers = init.headers as Record<string, string>
    streams.push({ url, method: init.method ?? 'GET', headers, body: init.body ? JSON.parse(String(init.body)) : undefined, push: init.exactStream })
    return new Promise(() => {})
  }
  const stage = createAttachmentStage()
  const chats = createChatSessions({ api, stage, fetch: streamFetch, now: () => NOW, upload })
  return { chats, streams, stage, api, calls: server.calls }
}

const texts = (v: ChatView) => v.rows.map((r) => `${r.kind}:${r.text}`)

const FS = {} as Parameters<NonNullable<Parameters<typeof createChatSessions>[0]['upload']>>[0]
const PICKED = { path: 'app:/tmp/picked/1.pdf', name: '이력서.pdf', type: 'application/pdf', size: 3 }

describe('chat sessions', () => {
  test('a picked file goes up only when its message is sent, and rides with it as a file', async () => {
    const uploaded: string[] = []
    const { chats, streams, stage } = setup(
      () => page([]),
      async (_fs, file) => {
        uploaded.push(file.name)
        return 's9'
      },
    )
    await chats.thread('b1', 0)
    stage.stage('b1', { kind: 'picked', id: 'file', title: PICKED.name, file: PICKED })
    expect(uploaded).toEqual([])
    chats.send('b1', '검토해 줘')
    void chats.thread('b1', 1, FS)
    await Bun.sleep(0)
    expect(uploaded).toEqual(['이력서.pdf'])
    expect(streams[0]?.body).toEqual({ text: '검토해 줘', attachments: [{ kind: 'file', id: 's9' }] })
  })

  test('an upload that fails ends the run with its words and sends nothing', async () => {
    const { DomainError } = await import('../domain/errors')
    const refuse = (status: number, reason?: string) => async () => {
      throw new DomainError({ kind: 'invalid', status, code: 'X', message: 'no', details: reason ? { reason } : null })
    }
    for (const [status, text, reason] of [
      [500, '파일을 올리지 못했어요. 네트워크를 확인하고 다시 올려 주세요.'],
      [400, '올릴 수 없는 파일이에요. PDF, Word, 텍스트 파일만 올릴 수 있어요.'],
      [413, '16MB까지 올릴 수 있어요. 크기를 줄여서 다시 올려 주세요.'],
      [413, '파일을 더 올릴 수 없어요. 올릴 수 있는 파일 수나 용량을 다 썼어요.', 'UPLOAD_QUOTA'],
    ] as const) {
      const { chats, streams, stage } = setup(() => page([]), refuse(status, reason))
      await chats.thread('b1', 0)
      stage.stage('b1', { kind: 'picked', id: 'file', title: PICKED.name, file: PICKED })
      chats.send('b1', '봐 줘')
      const v = (await chats.thread('b1', 1, FS)) as ChatView
      expect(streams).toHaveLength(0)
      expect(texts(v)).toEqual(['user:봐 줘', `notice:${text}`])
      expect(v.running).toBe(false)
    }
  })

  test('opening reads the newest transcript page and draws its turns oldest first', async () => {
    const { chats, streams, calls } = setup(() => page([turn('t2', '두 번째', '네'), turn('t1', '처음', '안녕하세요')]))
    const v = (await chats.thread('b1', 0)) as ChatView
    expect(calls[0]?.headers['A2UI-Version']).toBe('1.0')
    expect(texts(v)).toEqual(['user:처음', 'bot:안녕하세요', 'user:두 번째', 'bot:네'])
    expect(v.running).toBe(false)
    expect(streams).toHaveLength(0)
  })

  test('a run under way is followed after the last stored frame', async () => {
    const live = { ...turn('t1', '찾아줘', '찾는 중'), status: 'RUNNING', assistant: null }
    const { chats, streams } = setup(() => page([live], null, { turnId: 't1', lastSeq: 1 }))
    void chats.thread('b1', 0)
    await Bun.sleep(0)
    expect(streams[0]?.url).toBe(`${BASE}/bots/b1/stream?after=1`)
    const v = streams[0]?.push(frame({ type: 'token', text: '이에요' }, 2, 't1'))
    expect(v?.rows.at(-1)?.text).toBe('찾는 중이에요')
    expect(v?.running).toBe(true)
  })

  test('a send posts the text with staged materials, folds tokens and resumes after a cut', async () => {
    const { chats, streams, stage } = setup(() => page([]))
    await chats.thread('b1', 0)
    stage.stage('b1', { kind: 'document', id: 'd1', title: '이력서' })
    const sent = chats.send('b1', '검토해 줘')
    expect(texts(sent)).toEqual(['user:검토해 줘'])
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    expect(streams[0]).toMatchObject({
      url: `${BASE}/bots/b1/messages/stream`,
      method: 'POST',
      body: { text: '검토해 줘', attachments: [{ kind: 'document', id: 'd1' }] },
    })
    expect(streams[0]?.headers).toMatchObject({
      Authorization: 'Bearer old',
      'X-Client-App': 'push-bot',
      'A2UI-Version': '1.0',
      'Idempotency-Key': 'key-1',
      'Content-Type': 'application/json',
    })
    expect(stage.peek('b1')).toEqual([])
    const push = streams[0]?.push ?? (() => sent)
    push(frame({ type: 'token', text: '좋아요, ' }, 1))
    expect(push(frame({ type: 'token', text: '볼게요' }, 2)).rows.at(-1)?.text).toBe('좋아요, 볼게요')
    expect(push(cut)).toMatchObject({ link: 'resume', delayMs: 1_000, running: true })
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.url).toBe(`${BASE}/bots/b1/stream?after=2`)
    expect(streams[1]?.headers['A2UI-Version']).toBe('1.0')
    expect(streams[1]?.headers['Idempotency-Key']).toBeUndefined()
    expect(streams[1]?.headers['Content-Type']).toBeUndefined()
    expect(streams[1]?.push(frame({ type: 'done', operation: null }, 3))).toMatchObject({ link: 'closed', running: false })
    chats.send('b1', '하나 더')
    void chats.thread('b1', 3)
    await Bun.sleep(0)
    expect(streams[2]?.headers['Idempotency-Key']).toBe('key-2')
  })

  test('a quick start posts its intent and document with the text and the staged materials', async () => {
    const { chats, streams, stage } = setup(() => page([]))
    await chats.thread('b1', 0)
    stage.stage('b1', { kind: 'posting', id: 'p1', title: '백엔드' })
    chats.send('b1', '점수를 올려 주세요', { intent: 'boost', documentId: 'd1' })
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    expect(streams[0]?.body).toEqual({
      text: '점수를 올려 주세요',
      intent: 'boost',
      attachments: [
        { kind: 'posting', id: 'p1' },
        { kind: 'document', id: 'd1' },
      ],
    })
  })

  test("a quick start with a full stage still sends its document, within push-be's 10 attachments", async () => {
    const { chats, streams, stage } = setup(() => page([]))
    await chats.thread('b1', 0)
    for (let i = 1; i <= 12; i++) stage.stage('b1', { kind: 'posting', id: `p${i}`, title: `공고 ${i}` })
    const sent = chats.send('b1', '점수를 올려 주세요', { intent: 'boost', documentId: 'd1' })
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const body = streams[0]?.body as { attachments: { id: string }[] } | undefined
    // The stage keeps the newest 10 (p3 to p12); the document takes one place, so the oldest staged (p3) goes, never the newest.
    expect(body?.attachments.map((a) => a.id)).toEqual(['p4', 'p5', 'p6', 'p7', 'p8', 'p9', 'p10', 'p11', 'p12', 'd1'])
    expect(sent.rows.find((r) => r.kind === 'user')?.label).toBe(['4', '5', '6', '7', '8', '9', '10', '11', '12'].map((n) => `공고 ${n}`).join(', '))
  })

  test("a sign-in or sign-out drops what was staged, so the next account's send carries none of it (fo-mobile resetDrafts)", async () => {
    const { chats, streams, stage } = setup(() => page([]))
    stage.stage('b1', { kind: 'picked', id: 'file', title: PICKED.name, file: PICKED })
    stage.stage('b2', { kind: 'document', id: 'd1', title: '이력서' })
    chats.clearAll()
    expect([stage.peek('b1'), stage.peek('b2')]).toEqual([[], []])
    await chats.thread('b2', 0)
    chats.send('b2', '봐 줘')
    void chats.thread('b2', 1)
    await Bun.sleep(0)
    expect(streams[0]?.body).toEqual({ text: '봐 줘' })
  })

  test('a quick start with no document sends the intent alone, and a plain send carries neither', async () => {
    const { chats, streams } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '마감 공고 정리', { intent: 'deadline_postings', documentId: '' })
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    expect(streams[0]?.body).toEqual({ text: '마감 공고 정리', intent: 'deadline_postings' })
    streams[0]?.push(frame({ type: 'done', operation: null }, 1))
    chats.send('b1', '그냥 말')
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toEqual({ text: '그냥 말' })
  })

  test('a quick start sent while a run works keeps its intent and document in the queue', async () => {
    const { chats, streams } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '첫 번째')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const first = streams[0]?.push ?? (() => ({}) as ChatView)
    first(frame({ type: 'token', text: '하는 중' }, 1))
    chats.send('b1', '비교해 줘', { intent: 'fit', documentId: 'd2' })
    first(frame({ type: 'done', operation: null }, 2))
    chats.flush('b1')
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toEqual({ text: '비교해 줘', intent: 'fit', attachments: [{ kind: 'document', id: 'd2' }] })
  })

  test('a 401 renews the session before reattaching, and a 204 rereads the transcript', async () => {
    let refreshed = 0
    const { chats, streams } = setup(({ url }) => {
      if (url.endsWith('/auth/refresh')) {
        refreshed += 1
        return json(200, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 } })
      }
      return page([turn('t1', '안녕', '끝났어요')])
    })
    await chats.thread('b1', 0)
    chats.send('b1', '계속')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(frame({ type: 'token', text: '하는 중' }, 4, 't2'))
    expect(streams[0]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })).toMatchObject({ link: 'resume', refresh: true, delayMs: 0 })
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(refreshed).toBe(1)
    expect(streams[1]?.headers.Authorization).toBe('Bearer new')
    expect(streams[1]?.push({ type: 'error', kind: 'Response', status: 204, message: '' })).toMatchObject({ link: 'reload' })
    const reread = (await chats.thread('b1', 3)) as ChatView
    expect(texts(reread)).toEqual(['user:안녕', 'bot:끝났어요'])
  })

  test('a send refused with 401 before any frame goes once more with the renewed token and the same key', async () => {
    let refreshed = 0
    const { chats, streams } = setup(({ url }) => {
      if (url.endsWith('/auth/refresh')) {
        refreshed += 1
        return json(200, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 } })
      }
      return page([])
    })
    await chats.thread('b1', 0)
    chats.send('b1', '공고 봐 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const first = streams[0]
    expect(first?.push({ type: 'error', kind: 'Response', status: 401, message: '' })).toMatchObject({ link: 'resend', running: true })
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(refreshed).toBe(1)
    expect(streams).toHaveLength(2)
    expect(streams[1]?.headers.Authorization).toBe('Bearer new')
    expect(streams[1]?.headers['Idempotency-Key']).toBe(first?.headers['Idempotency-Key'])
    expect(streams[1]?.body).toEqual(first?.body)
    const shown = streams[1]?.push(frame({ type: 'token', text: '읽었어요' }, 1)) as ChatView
    expect(texts(shown)).toEqual(['user:공고 봐 줘', 'bot:읽었어요'])
  })

  test('a second 401 on the resent send ends the run with an error and sends nothing more', async () => {
    const { chats, streams } = setup(({ url }) =>
      url.endsWith('/auth/refresh') ? json(200, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 } }) : page([]),
    )
    await chats.thread('b1', 0)
    chats.send('b1', '해 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    const ended = streams[1]?.push({ type: 'error', kind: 'Response', status: 401, message: '' }) as ChatView
    expect(ended).toMatchObject({ link: 'closed', running: false })
    expect(ended.rows.at(-1)).toMatchObject({ kind: 'notice', id: 'err-1' })
    await chats.thread('b1', 3)
    expect(streams).toHaveLength(2)
  })

  const refusedOnce = async (route: Parameters<typeof setup>[0]) => {
    const t = setup(route)
    await t.chats.thread('b1', 0)
    t.chats.send('b1', '해 줘')
    void t.chats.thread('b1', 1)
    await Bun.sleep(0)
    t.streams[0]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })
    let release: (token: string) => void = () => {}
    t.api.renewToken = () => new Promise((r) => (release = r))
    return { ...t, release: (token: string) => release(token) }
  }

  test('a stop while the token renews for a resend lets the message go: nothing more is posted', async () => {
    const { chats, streams, release } = await refusedOnce(({ url }) =>
      url.endsWith('/stream/cancel') ? json(409, { error: { code: 'CONFLICT', message: 'no run' } }) : page([]),
    )
    const resent = chats.thread('b1', 2)
    const stopped = await chats.stop('b1')
    release('new')
    const after = (await resent) as ChatView
    expect(streams).toHaveLength(1)
    expect([stopped.link, after.link, after.running]).toEqual(['closed', 'closed', false])
  })

  test('a clear while the token renews for a resend posts nothing into the cleared chat', async () => {
    const { chats, streams, release } = await refusedOnce(({ method }) => (method === 'DELETE' ? json(204, null) : page([])))
    const resent = chats.thread('b1', 2)
    const cleared = await chats.clear('b1')
    release('new')
    const after = (await resent) as ChatView
    expect(streams).toHaveLength(1)
    expect([cleared.rows, after.rows, after.running]).toEqual([[], [], false])
  })

  test('a sign-out while the token renews for a resend posts nothing', async () => {
    const { chats, streams, release } = await refusedOnce(() => page([]))
    const resent = chats.thread('b1', 2)
    chats.clearAll()
    release('new')
    await resent
    expect(streams).toHaveLength(1)
  })

  test('a renewal that fails before the resend ends the run with an error and posts nothing more', async () => {
    const { chats, streams, api } = await refusedOnce(() => page([]))
    api.renewToken = () => Promise.reject(new Error('offline'))
    const ended = (await chats.thread('b1', 2)) as ChatView
    expect(streams).toHaveLength(1)
    expect(ended).toMatchObject({ link: 'closed', running: false })
    expect(ended.rows.at(-1)).toMatchObject({ kind: 'notice' })
  })

  test('a 401 after a frame without a seq is not a refused send: it ends without posting again', async () => {
    const { chats, streams } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '해 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push({ type: 'message', data: JSON.stringify({ type: 'status', text: '읽는 중', phase: 'working', at: AT, turn: 'job-1' }) })
    const ended = streams[0]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })
    expect(ended).toMatchObject({ link: 'closed', running: false })
    await chats.thread('b1', 2)
    expect(streams).toHaveLength(1)
  })

  const sendingWhileRenewing = async (route: Parameters<typeof setup>[0]) => {
    const t = setup(route)
    await t.chats.thread('b1', 0)
    let release: (token: string) => void = () => {}
    t.api.freshToken = () => new Promise((r) => (release = r))
    t.chats.send('b1', '해 줘')
    const sent = t.chats.thread('b1', 1)
    await Bun.sleep(0)
    return { ...t, sent, release: (token: string) => release(token) }
  }

  test('a stop while the token renews for a send lets the message go: nothing is posted', async () => {
    const { chats, streams, sent, release } = await sendingWhileRenewing(({ url }) =>
      url.endsWith('/stream/cancel') ? json(409, { error: { code: 'CONFLICT', message: 'no run' } }) : page([]),
    )
    const stopped = await chats.stop('b1')
    release('new')
    const after = (await sent) as ChatView
    expect(streams).toHaveLength(0)
    expect([stopped.link, after.link, after.running]).toEqual(['closed', 'closed', false])
  })

  test('a clear while the token renews for a send posts nothing into the cleared chat', async () => {
    const { chats, streams, sent, release } = await sendingWhileRenewing(({ method }) => (method === 'DELETE' ? json(204, null) : page([])))
    const cleared = await chats.clear('b1')
    release('new')
    const after = (await sent) as ChatView
    expect(streams).toHaveLength(0)
    expect([cleared.rows, after.rows, after.running]).toEqual([[], [], false])
  })

  test('a stop and a new send while the first send waits for its token post only the new message', async () => {
    const { chats, streams, api } = setup(({ url }) =>
      url.endsWith('/stream/cancel') ? json(409, { error: { code: 'CONFLICT', message: 'no run' } }) : page([]),
    )
    await chats.thread('b1', 0)
    const waiting: ((token: string) => void)[] = []
    api.freshToken = () => new Promise((r) => waiting.push(r))
    chats.send('b1', '첫 번째')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    await chats.stop('b1')
    chats.send('b1', '두 번째')
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    for (const release of waiting) release('new')
    await Bun.sleep(0)
    expect(streams.map((o) => o.body)).toEqual([{ text: '두 번째' }])
  })

  test('a sign-out while the token renews for a send posts nothing', async () => {
    const { chats, streams, sent, release } = await sendingWhileRenewing(() => page([]))
    chats.clearAll()
    release('new')
    await sent
    expect(streams).toHaveLength(0)
  })

  test('a send while a run works is held, keeps the running stream, and goes when the run is done', async () => {
    const { chats, streams } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '첫 번째')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const first = streams[0]?.push ?? (() => ({}) as ChatView)
    first(frame({ type: 'token', text: '하는 중' }, 1))
    const held = chats.send('b1', '두 번째')
    const third = chats.send('b1', '세 번째')
    expect(held.sending).toBe(false)
    expect(texts(third).slice(-2)).toEqual(['queued:두 번째', 'queued:세 번째'])
    expect(chats.flush('b1').sending).toBe(false)
    const done = first(frame({ type: 'done', operation: null }, 2))
    expect(texts(done)).toEqual(['user:첫 번째', 'bot:하는 중', 'queued:두 번째', 'queued:세 번째'])
    expect(done.flushable).toBe(true)
    const next = chats.flush('b1')
    expect(next).toMatchObject({ sending: true, flushable: false, running: true })
    expect(texts(next).slice(-2)).toEqual(['user:두 번째', 'queued:세 번째'])
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toEqual({ text: '두 번째' })
  })

  test('a stop answered 409 is a finished stop, 403 and other failures keep the run and say why', async () => {
    let status = 409
    const { chats } = setup(({ url }) => (url.endsWith('/stream/cancel') ? json(status, { error: { code: 'X', message: 'x' } }) : page([])))
    await chats.thread('b1', 0)
    chats.send('b1', '해 줘')
    status = 403
    expect(await chats.stop('b1')).toMatchObject({ running: true, stopError: '다른 담당자가 시작한 작업이라 멈출 수 없어요' })
    status = 500
    expect(await chats.stop('b1')).toMatchObject({ running: true, stopError: '멈추지 못했어요. 한 번 더 눌러 주세요' })
    status = 409
    const v = await chats.stop('b1')
    expect(v).toMatchObject({ running: false, stopError: '' })
    expect(v.rows.at(-1)?.text).toBe('중지했어요. 고치던 내용은 반영하지 않았어요.')
  })

  test('a stream let go by a stop no longer changes the chat', async () => {
    const { chats, streams } = setup(({ url }) => (url.endsWith('/stream/cancel') ? json(200, { data: { status: 'CANCELLED', resumable: false } }) : page([])))
    await chats.thread('b1', 0)
    chats.send('b1', '해 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    await chats.stop('b1')
    const late = streams[0]?.push(frame({ type: 'token', text: '늦은 토큰' }, 1))
    expect(late?.rows.some((r) => r.text === '늦은 토큰')).toBe(false)
  })

  test('a token renewal that fails ends the run with an error, never a run stuck on 생각 중', async () => {
    const { chats, api } = setup(() => page([]))
    await chats.thread('b1', 0)
    api.freshToken = () => Promise.reject(new Error('offline'))
    chats.send('b1', '해 줘')
    const v = (await chats.thread('b1', 1)) as ChatView
    expect(v).toMatchObject({ running: false, link: 'closed' })
    expect(v.rows.at(-1)).toMatchObject({ kind: 'notice', text: '작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?' })
  })

  test('a renewal that fails while resuming counts as another cut, and a failed reread ends with an error', async () => {
    let fail = false
    const { chats, streams, api } = setup(() => (fail ? json(500, { error: { code: 'INTERNAL', message: 'down' } }) : page([])))
    await chats.thread('b1', 0)
    chats.send('b1', '해 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(frame({ type: 'token', text: '반' }, 1))
    streams[0]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })
    api.renewToken = () => Promise.reject(new Error('offline'))
    const retried = (await chats.thread('b1', 2)) as ChatView
    expect(retried).toMatchObject({ link: 'resume', delayMs: 2_000, running: true })
    api.renewToken = async () => 'new'
    api.freshToken = async () => 'new'
    void chats.thread('b1', 3)
    await Bun.sleep(0)
    expect(streams[1]?.push({ type: 'error', kind: 'Response', status: 204, message: '' })).toMatchObject({ link: 'reload' })
    fail = true
    const reread = (await chats.thread('b1', 4)) as ChatView
    expect(reread).toMatchObject({ link: 'closed', running: false })
    expect(reread.rows.at(-1)?.kind).toBe('notice')
  })

  test("a done frame's sources go on its answer at once, with no transcript read (push-be #495)", async () => {
    const { chats, streams, calls } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '비교해 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(frame({ type: 'token', text: '비교했어요' }, 1))
    const v = streams[0]?.push(frame({ type: 'done', operation: null, sources: [{ kind: 'posting', id: 'p1', title: '토스' }] }, 2)) as ChatView
    expect(v.rows.at(-1)?.sources.map((x) => x.path)).toEqual(['/materials/posting/p1'])
    expect(v).toMatchObject({ running: false, link: 'closed' })
    expect(calls.filter((c) => c.url.includes('/transcript'))).toHaveLength(1)
  })

  test('stop cancels the run and says so in the thread', async () => {
    const { chats, calls } = setup(({ url }) => (url.endsWith('/stream/cancel') ? json(200, { data: { status: 'CANCELLED', resumable: true } }) : page([])))
    await chats.thread('b1', 0)
    chats.send('b1', '오래 걸리는 일')
    const v = await chats.stop('b1')
    expect(calls.at(-1)).toMatchObject({ method: 'POST', url: `${BASE}/bots/b1/stream/cancel` })
    expect(v.running).toBe(false)
    expect(v.rows.at(-1)).toMatchObject({ kind: 'notice', text: '작업을 중지했어요. 어떻게 할지 알려 주세요.' })
  })

  test('older pages load on demand and until a searched message is among them', async () => {
    const { chats } = setup(({ url }) => {
      if (url.includes('cursor=c2')) return page([turn('t1', '아주 예전', '옛 답')])
      if (url.includes('cursor=c1')) return page([turn('t2', '예전', '답')], 'c2')
      return page([turn('t3', '최근', '새 답')], 'c1')
    })
    await chats.thread('b1', 0)
    expect(await chats.older('b1', 1, '')).toMatchObject({ hasMore: true, focusId: '' })
    const found = await chats.older('b1', 1, 'a-t1')
    expect(found.rows.map((r) => r.text)).toEqual(['아주 예전', '옛 답', '예전', '답'])
    expect(found).toMatchObject({ hasMore: false, focusId: 't1:1' })
    expect((await chats.older('b1', 1, 'm-t3')).focusId).toBe('m-t3')
  })

  test('a reread after new turns pages back from its own first page, so no turn between the two first pages goes missing', async () => {
    let first = page([turn('t3', '셋', '답3')], 'c1')
    const { chats } = setup(({ url }) => {
      if (url.includes('cursor=c1')) return page([turn('t2', '둘', '답2')], 'c0')
      if (url.includes('cursor=c0')) return page([turn('t1', '하나', '답1')])
      if (url.includes('cursor=n1')) return page([turn('t3', '셋', '답3')], 'c1')
      return first
    })
    await chats.thread('b1', 0)
    expect((await chats.older('b1', 1, '')).rows.map((r) => r.text)).toEqual(['둘', '답2'])
    first = page([turn('t4', '넷', '답4')], 'n1')
    const reread = (await chats.thread('b1', 0)) as ChatView
    const older = await chats.older('b1', 1, '')
    expect([...older.rows, ...reread.rows].map((r) => r.text)).toEqual(['셋', '답3', '넷', '답4'])
    expect(older.hasMore).toBe(true)
  })

  test('find marks keep the older pages after a reread empties them', async () => {
    const { chats } = setup(({ url }) => (url.includes('cursor=c1') ? page([turn('t1', '예전 토스', '답')]) : page([turn('t2', '최근', '새 답')], 'c1')))
    await chats.thread('b1', 0)
    await chats.older('b1', 1, '')
    await chats.thread('b1', 0)
    const marked = await chats.marked('b1', '토스', 'm-t1', 0, 1)
    expect(marked.rows.map((r) => r.id)).toEqual(['m-t1', 't1:1', 'm-t2', 't2:1'])
    expect(marked.rows[0]?.marked.parts.some((p) => p.mark === 2)).toBe(true)
  })

  test('two older reads at once add each page once', async () => {
    const { chats } = setup(({ url }) => (url.includes('cursor=c1') ? page([turn('t1', '예전', '답')]) : page([turn('t2', '최근', '새 답')], 'c1')))
    await chats.thread('b1', 0)
    const [a, b] = await Promise.all([chats.older('b1', 1, ''), chats.older('b1', 1, '')])
    expect(a.rows.map((r) => r.id)).toEqual(['m-t1', 't1:1'])
    expect(b.rows.map((r) => r.id)).toEqual(['m-t1', 't1:1'])
  })

  test('a searched message the chat does not hold stops the paging after WANT_PAGES more pages', async () => {
    const { chats, calls } = setup(({ url }) => {
      const n = Number(new URL(url).searchParams.get('cursor') ?? 0)
      return page([turn(`t${n}`, `질문 ${n}`, '답')], String(n + 1))
    })
    await chats.thread('b1', 0)
    const v = await chats.older('b1', 1, 'gone')
    expect(v).toMatchObject({ hasMore: true, focusId: '' })
    expect(calls.filter((c) => c.url.includes('cursor='))).toHaveLength(1 + WANT_PAGES)
  })

  const refusal = (code: string, details: Record<string, unknown> = {}, status = 403): ExactStreamEvent => ({
    type: 'error',
    kind: 'Response',
    status,
    message: `HTTP ${status}`,
    data: JSON.stringify({ error: { code, message: '막혔어요', details } }),
  })

  const granting = ({ url, method }: { url: string; method: string }) =>
    url.endsWith('/me/consents') && method === 'PUT'
      ? json(200, { data: { referenceData: true } })
      : url.endsWith('/me/settings') && method === 'PATCH'
        ? json(200, { data: {} })
        : page([])

  test('a send with a material held behind a run keeps its chip: queued plain, then the bubble names it when it goes', async () => {
    const { chats, streams, stage } = setup(() => page([]))
    await chats.thread('b1', 0)
    chats.send('b1', '첫 번째')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    stage.stage('b1', { kind: 'document', id: 'd1', title: '이력서.pdf' })
    const held = chats.send('b1', '이것도 봐 줘')
    expect(held.rows.at(-1)).toMatchObject({ kind: 'queued', text: '이것도 봐 줘', label: '' })
    streams[0]?.push(frame({ type: 'done', operation: null }, 1))
    const next = chats.flush('b1')
    expect(next.rows.at(-1)).toMatchObject({ kind: 'user', text: '이것도 봐 줘', label: '이력서' })
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toMatchObject({ text: '이것도 봐 줘', attachments: [{ kind: 'document', id: 'd1' }] })
    expect(streams[1]?.body).not.toHaveProperty('chips')
  })

  test('a send with a material refused for the consent keeps its chip and posts again without it in the body', async () => {
    const { chats, streams, stage } = setup(granting)
    await chats.thread('b1', 0)
    stage.stage('b1', { kind: 'document', id: 'd1', title: '이력서.pdf' })
    chats.send('b1', '서류 봐 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const held = streams[0]?.push(refusal('CONSENT_REQUIRED'))
    expect(held?.rows).toMatchObject([{ kind: 'user', text: '서류 봐 줘', label: '이력서' }])
    expect(await chats.grant('b1')).toBe(true)
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toMatchObject({ text: '서류 봐 줘', attachments: [{ kind: 'document', id: 'd1' }] })
    expect(streams[1]?.body).not.toHaveProperty('chips')
    expect(streams[1]?.push(frame({ type: 'token', text: '봤어요' }, 1)).rows[0]).toMatchObject({ label: '이력서' })
  })

  test('a send refused for the consent is held, and posts again once the person agrees', async () => {
    const { chats, streams, calls } = setup(granting)
    await chats.thread('b1', 0)
    chats.send('b1', '서류 봐 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const held = streams[0]?.push(refusal('CONSENT_REQUIRED'))
    expect(held).toMatchObject({ consent: true, running: false, link: 'closed', flushable: false })
    expect(held?.rows.map((r) => `${r.kind}:${r.text}`)).toEqual(['user:서류 봐 줘'])
    expect(await chats.grant('b1')).toBe(true)
    // fo-mobile grantReferenceAccess also turns on allowAiReadMyFiles, so the next send is not refused again.
    expect(calls.slice(-2)).toMatchObject([
      { method: 'PUT', url: `${BASE}/me/consents`, body: { referenceData: true } },
      { method: 'PATCH', url: `${BASE}/me/settings`, body: { allowAiReadMyFiles: true } },
    ])
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]).toMatchObject({ url: `${BASE}/bots/b1/messages/stream`, method: 'POST', body: { text: '서류 봐 줘' } })
    const view = streams[1]?.push(frame({ type: 'token', text: '봤어요' }, 1))
    expect(view).toMatchObject({ consent: false, running: true })
    expect(view?.rows.map((r) => r.text)).toEqual(['서류 봐 줘', '봤어요'])
  })

  test('the message sent again after the consent also goes once more after a 401, with its key', async () => {
    const { chats, streams } = setup(({ url, method }) =>
      url.endsWith('/auth/refresh') ? json(200, { data: { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 } }) : granting({ url, method }),
    )
    await chats.thread('b1', 0)
    chats.send('b1', '서류 봐 줘')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(refusal('CONSENT_REQUIRED'))
    await chats.grant('b1')
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.push({ type: 'error', kind: 'Response', status: 401, message: '' })).toMatchObject({ link: 'resend', running: true })
    void chats.thread('b1', 3)
    await Bun.sleep(0)
    expect(streams).toHaveLength(3)
    expect(streams[2]?.headers.Authorization).toBe('Bearer new')
    expect(streams[2]?.headers['Idempotency-Key']).toBe(streams[1]?.headers['Idempotency-Key'])
    expect(streams[2]?.body).toEqual({ text: '서류 봐 줘' })
  })

  test('a held message stays when the sheet closes, a new send queues behind it, and both go after the consent', async () => {
    const { chats, streams } = setup(granting)
    await chats.thread('b1', 0)
    chats.send('b1', '하나')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(refusal('CONSENT_REQUIRED'))
    const again = chats.send('b1', '둘')
    expect(again).toMatchObject({ consent: true, sending: false })
    expect(again.rows.map((r) => `${r.kind}:${r.text}`)).toEqual(['user:하나', 'queued:둘'])
    await chats.grant('b1')
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams[1]?.body).toMatchObject({ text: '하나' })
    streams[1]?.push(frame({ type: 'done', operation: null }, 1))
    expect(chats.flush('b1')).toMatchObject({ sending: true })
  })

  test('a consent that cannot be saved keeps the message held for another try', async () => {
    const { chats, streams } = setup(({ url, method }) =>
      url.endsWith('/me/consents') && method === 'PUT' ? json(500, { error: { code: 'X', message: 'x' } }) : page([]),
    )
    await chats.thread('b1', 0)
    chats.send('b1', '하나')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    streams[0]?.push(refusal('CONSENT_REQUIRED'))
    expect(await chats.grant('b1')).toBe(false)
    expect(chats.flush('b1')).toMatchObject({ consent: true, running: false })
  })

  test('a busy queue says how long to wait, and the consent read says whether it is off', async () => {
    const { chats, streams } = setup(({ url }) => (url.endsWith('/me/consents') ? json(200, { data: { referenceData: false } }) : page([])))
    await chats.thread('b1', 0)
    chats.send('b1', '하나')
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    const busy = streams[0]?.push(refusal('QUEUE_BUSY', { retryAfterSec: 12 }, 429))
    expect(busy?.rows.at(-1)).toMatchObject({ kind: 'notice', text: '지금 요청이 많아요. 12초 뒤에 다시 보내 주세요.' })
    expect(await chats.consentOff()).toBe(true)
  })

  test('only rows that arrive after the chat opened are live, and a running line counts its seconds', async () => {
    const { chats, streams } = setup(() => page([turn('t1', '처음', '안녕하세요')]))
    const opened = (await chats.thread('b1', 0)) as ChatView
    expect(opened.rows.map((r) => r.live)).toEqual([false, false])
    expect(opened.elapsed).toBe(-1)
    const sent = chats.send('b1', '새 질문')
    expect(sent.rows.map((r) => r.live)).toEqual([false, false, true])
    expect(sent.elapsed).toBe(0)
    void chats.thread('b1', 1)
    await Bun.sleep(0)
    expect(streams[0]?.push(frame({ type: 'token', text: '답이에요' }, 1)).rows.at(-1)).toMatchObject({ text: '답이에요', live: true })
  })

  test('find marks every hit word by word and stresses the current one in its message', async () => {
    const { chats } = setup(() => page([turn('t1', '토스 공고', '토스는 토스트가 아니에요')]))
    await chats.thread('b1', 0)
    const marked = await chats.marked('b1', '토스', 'a-t1', 1, 0)
    // The hits are found through the word joiners, and the drawn line keeps its words whole across the hit edges.
    expect(marked.rows[0]?.marked.parts.map((p) => p.text).join('')).toBe(keepHangulWords('토스 공고'))
    expect(marked.rows[1]?.blocks[0]?.lines[0]?.parts.map((p) => p.text).join('')).toBe(keepHangulWords('토스는 토스트가 아니에요'))
    expect(marked.rows[0]?.marked.parts.map((p) => [p.text.replaceAll(WORD_JOINER, ''), p.mark])).toEqual([
      ['토스', 1],
      [' 공고', 0],
    ])
    const parts = marked.rows[1]?.blocks[0]?.lines[0]?.parts.map((p) => [p.text.replaceAll(WORD_JOINER, ''), p.mark])
    expect(parts).toEqual([
      ['토스', 1],
      ['는 ', 0],
      ['토스', 2],
      ['트가 아니에요', 0],
    ])
  })
})

describe.each(A2UI_VERSIONS)('answering a %s card (fo-mobile answerSurface)', (version) => {
  const card = rawFixture('choice-single', version)
  const waitingOn = async (route: Parameters<typeof fakeServer>[0]) => {
    const env = setup((call) => {
      if (call.url.includes('/approvals/')) return route(call)
      if (call.url.endsWith('/stream/cancel')) return json(409, { error: { code: 'CONFLICT', message: 'nothing runs' } })
      if (call.method === 'DELETE') return new Response(null, { status: 204 })
      return page([])
    })
    await env.chats.thread('b1', 0)
    env.chats.send('b1', '분석해 줘')
    void env.chats.thread('b1', 1)
    await Bun.sleep(0)
    const push = (e: ExactStreamEvent) => env.streams.at(-1)?.push(e) as ChatView
    push(frame({ type: 'a2ui', kind: card.kind, surfaceId: card.surfaceId, messages: card.messages }, 1))
    const v = push(frame({ type: 'done', operation: null, awaiting: 'choice' }, 2))
    return { ...env, v }
  }
  const choiceOf = (v: ChatView) => v.rows.find((r) => r.kind === 'surface')?.card[0]?.nodes.find((n) => n.type === 'PushChoice')?.choice[0]

  test('a chat reopened on a waiting card still answers it, unless that turn failed, was stopped or the card was answered', async () => {
    const stored = (status: string, name = 'choice-single') => {
      const c = rawFixture(name, version)
      return {
        ...turn('t1', '분석해 줘', ''),
        status,
        events: [{ type: 'a2ui', kind: c.kind, surfaceId: c.surfaceId, messages: c.messages, seq: 1, at: AT }],
        assistant: null,
      }
    }
    const reopened = async (t: unknown) => {
      const env = setup((call) => (call.url.includes('/approvals/') ? json(200, { data: {} }) : page([t])))
      return { ...env, v: (await env.chats.thread('b1', 0)) as ChatView }
    }
    const { chats, calls, v } = await reopened(stored('DONE'))
    expect([v.answerable, v.awaiting, v.status, v.failed]).toEqual([card.surfaceId, false, '', true])
    expect(choiceOf(v)?.live).toBe(true)
    chats.answer('b1', card.surfaceId, 'ready', [])
    await chats.thread('b1', 1)
    expect(calls.at(-1)).toMatchObject({ method: 'POST', url: `${BASE}/bots/b1/approvals/${card.surfaceId}`, body: { optionId: 'ready' } })
    for (const t of [stored('FAILED'), stored('CANCELLED'), stored('DONE', 'choice-single-answered')]) expect((await reopened(t)).v.answerable).toBe('')
  })

  test('the card waiting for an answer is the one the view lets answer', async () => {
    const { v } = await waitingOn(() => json(202, { data: {} }))
    expect(v.answerable).toBe(card.surfaceId)
    expect(choiceOf(v)?.live).toBe(true)
  })

  test('an answer closes the card at once, posts it, and a 202 follows the resumed run after the last frame', async () => {
    const { chats, streams, calls } = await waitingOn(() => json(202, { data: { id: card.surfaceId, status: 'APPROVED', optionId: 'ready' } }))
    const closed = chats.answer('b1', card.surfaceId, 'ready', [])
    expect(choiceOf(closed)).toMatchObject({ open: false, live: false })
    expect([closed.running, closed.sending, closed.answerable]).toEqual([true, true, ''])
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(calls.at(-1)).toMatchObject({ method: 'POST', url: `${BASE}/bots/b1/approvals/${card.surfaceId}`, body: { optionId: 'ready' } })
    expect(streams.at(-1)?.url).toBe(`${BASE}/bots/b1/stream?after=2`)
    expect(
      streams
        .at(-1)
        ?.push(frame({ type: 'token', text: '분석을 시작해요' }, 3))
        .rows.at(-1)?.text,
    ).toBe('분석을 시작해요')
  })

  test('a 200 ends the run; only the waiting card answers, once', async () => {
    const { chats, calls } = await waitingOn(() => json(200, { data: {} }))
    expect(chats.answer('b1', 'other', 'ready', []).sending).toBe(false)
    chats.answer('b1', card.surfaceId, 'ready', [])
    expect(chats.answer('b1', card.surfaceId, 'cancel', []).answerable).toBe('')
    const v = (await chats.thread('b1', 2)) as ChatView
    expect([v.running, v.sending]).toEqual([false, false])
    expect(calls.filter((c) => c.url.includes('/approvals/'))).toHaveLength(1)
  })

  for (const [status, code, text] of [
    [410, 'APPROVAL_EXPIRED', '시간이 지나서 답할 수 없어요. 다시 보내 주세요.'],
    [400, 'VALIDATION_ERROR', '작업을 이어가지 못했어요. 다시 보내 주세요.'],
    [404, 'NOT_FOUND', '작업을 이어가지 못했어요. 다시 보내 주세요.'],
  ] as const) {
    test(`a ${code} reopens the card for an answer and shows fo-mobile's error text, without sending again`, async () => {
      const { chats, calls } = await waitingOn(() => json(status, { error: { code, message: 'no' } }))
      chats.answer('b1', card.surfaceId, 'ready', [])
      const v = (await chats.thread('b1', 2)) as ChatView
      expect(choiceOf(v)).toMatchObject({ open: true, live: true })
      expect([v.answerable, v.running, v.rows.at(-1)?.text]).toEqual([card.surfaceId, false, text])
      expect(calls.filter((c) => c.url.includes('/approvals/'))).toHaveLength(1)
    })
  }

  test('what the person picks in a card is kept and drawn in its view', async () => {
    const { chats } = await waitingOn(() => json(202, { data: {} }))
    const v = chats.edit('b1', card.surfaceId, [{ path: '/selected', kind: 'json', value: '{"q":["cancel"]}' }])
    expect(choiceOf(v)?.questions[0]?.options.map((o) => [o.id, o.on])).toEqual([
      ['ready', false],
      ['cancel', true],
    ])
  })

  test('a message sent while the card waits closes it with no pick, as fo-mobile send does', async () => {
    const { chats, streams } = await waitingOn(() => json(202, { data: {} }))
    const v = chats.send('b1', '다른 회사로 해 줘')
    expect(choiceOf(v)).toMatchObject({ open: false, live: false })
    expect(choiceOf(v)?.questions[0]?.options.map((o) => [o.on, o.dim])).toEqual([
      [false, true],
      [false, true],
    ])
    expect([v.answerable, v.running, v.rows.at(-1)?.text]).toEqual(['', true, '다른 회사로 해 줘'])
    void chats.thread('b1', 2)
    await Bun.sleep(0)
    expect(streams.at(-1)).toMatchObject({ method: 'POST', body: { text: '다른 회사로 해 줘' } })
  })

  test("an answer lost to the network reopens the card with the lost-connection words, as fo-mobile's failRun does", async () => {
    const { chats } = await waitingOn(() => {
      throw new TypeError('Load failed')
    })
    chats.answer('b1', card.surfaceId, 'ready', [])
    const v = (await chats.thread('b1', 2)) as ChatView
    expect(v.answerable).toBe(card.surfaceId)
    expect(v.rows.at(-1)).toMatchObject({ kind: 'notice', text: '작업 중 문제가 생겼어요. 연결이 끊겼어요. 다시 해 볼까요?' })
  })

  const held = () => {
    let reply: (r: Response) => void = () => {}
    const response = new Promise<Response>((resolve) => {
      reply = resolve
    })
    return { route: () => response, reply }
  }

  test('a stop while the answer is out lets a late 202 go: nothing follows and the run stays stopped', async () => {
    const answerReply = held()
    const { chats, streams } = await waitingOn(answerReply.route)
    chats.answer('b1', card.surfaceId, 'ready', [])
    const posted = chats.thread('b1', 2) as Promise<ChatView>
    await Bun.sleep(0)
    const stopped = await chats.stop('b1')
    expect(stopped.running).toBe(false)
    const before = streams.length
    answerReply.reply(json(202, { data: {} }))
    const v = await posted
    expect([streams.length, v.running]).toEqual([before, false])
  })

  test('a clear while the answer is out keeps the cleared chat: the late reply changes nothing', async () => {
    const answerReply = held()
    const { chats, streams } = await waitingOn(answerReply.route)
    chats.answer('b1', card.surfaceId, 'ready', [])
    const posted = chats.thread('b1', 2) as Promise<ChatView>
    await Bun.sleep(0)
    const cleared = await chats.clear('b1')
    const before = streams.length
    answerReply.reply(json(410, { error: { code: 'APPROVAL_EXPIRED', message: 'no' } }))
    const v = await posted
    expect([streams.length, v.rows, v.version >= cleared.version]).toEqual([before, [], true])
    expect((await chats.thread('b1', 3)) as ChatView).toMatchObject({ rows: [], running: false })
  })
})
