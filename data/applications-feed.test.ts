import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore, type Route } from '../tests/fakes'
import { createApplicationsFeed } from './applications-feed'
import { SESSION_SECRET } from './auth/session-store'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000

const app = (id: string, stage: string, appliedAt: string | null = '2026-10-14T00:00:00Z') => ({
  id,
  revision: 1,
  jobId: `job-${id}`,
  company: '푸시',
  title: `공고 ${id}`,
  stage,
  appliedAt,
  createdAt: '2026-10-01T00:00:00Z',
})

const setup = (route: Route) => {
  const server = fakeServer(route)
  const store = memoryStore({
    [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }),
  })
  const { api } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
  return { ...server, feed: createApplicationsFeed(api) }
}

const pages: Route = ({ url }) =>
  url.includes('cursor=c1')
    ? json(200, { data: [app('3', 'OFFER')], page: { nextCursor: null, hasMore: false, total: 3 } })
    : json(200, { data: [app('1', 'APPLIED'), app('2', 'READY', null)], page: { nextCursor: 'c1', hasMore: true, total: 3 } })

describe('applications feed', () => {
  test('asks for the applied list and drops applications that were never sent', async () => {
    const { feed, calls } = setup(pages)
    const view = await feed.load(0)
    expect(calls[0]?.url).toBe(`${BASE}/applications?limit=50&applied=true`)
    expect(view.rows.map((r) => r.id)).toEqual(['1'])
    expect(view).toMatchObject({ total: 3, hasMore: true })
  })

  test('a row carries the badge, the meta line and both posting links', async () => {
    const { feed } = setup(pages)
    const [row] = (await feed.load(0)).rows
    expect(row).toMatchObject({
      label: '푸시 공고 1 지원함',
      meta: '푸시 · 10월 14일',
      badge: '지원함',
      solid: false,
      appUrl: 'push://postings/job-1',
    })
  })

  test('more appends the next page by cursor and stops at the last page', async () => {
    const { feed, calls } = setup(pages)
    await feed.load(0)
    await feed.more(0)
    const view = await feed.load(0)
    expect(view.rows.map((r) => r.id)).toEqual(['1', '3'])
    expect(view.hasMore).toBe(false)
    await feed.more(0)
    expect(calls).toHaveLength(2)
  })

  test('a next page that fails answers not ok, keeps the list, and the next more reads that page again', async () => {
    let fail = true
    const { feed, calls } = setup((call) => (fail && call.url.includes('cursor=c1') ? json(500, { error: { code: 'X', message: 'down' } }) : pages(call)))
    await feed.load(0)
    expect(await feed.more(0)).toEqual({ ok: false })
    expect((await feed.load(0)).rows.map((r) => r.id)).toEqual(['1'])
    fail = false
    expect(await feed.more(0)).toEqual({ ok: true })
    expect((await feed.load(0)).rows.map((r) => r.id)).toEqual(['1', '3'])
    expect(calls).toHaveLength(3)
  })

  test('a row opens the posting by its postingId, and the jobs row id only when the server sends none', async () => {
    const { feed } = setup(() =>
      json(200, {
        data: [{ ...app('1', 'APPLIED'), postingId: 'post-1' }, app('2', 'APPLIED')],
        page: { nextCursor: null, hasMore: false, total: 2 },
      }),
    )
    const rows = (await feed.load(0)).rows
    expect(rows.map((r) => [r.appUrl, r.webUrl.split('/postings/')[1]])).toEqual([
      ['push://postings/post-1', 'post-1'],
      ['push://postings/job-2', 'job-2'],
    ])
  })

  test('an application with a null postingId has no posting link: the jobs row id opens none', async () => {
    const { feed } = setup(() => json(200, { data: [{ ...app('1', 'APPLIED'), postingId: null }], page: { nextCursor: null, hasMore: false, total: 1 } }))
    const [row] = (await feed.load(0)).rows
    expect(row).toMatchObject({ sourceUrl: '', appUrl: '', webUrl: '' })
  })

  test('a row answers the original link the list gave, http(s) only, and never asks for the job', async () => {
    const { feed, calls } = setup(() =>
      json(200, {
        data: [
          { ...app('1', 'APPLIED'), postingId: null, sourceUrl: 'https://careers.example.com/1' },
          { ...app('2', 'APPLIED'), postingId: null, sourceUrl: 'javascript:alert(1)' },
          { ...app('3', 'APPLIED'), postingId: null, sourceUrl: null },
          { ...app('4', 'APPLIED'), postingId: null, sourceUrl: 'https://velog.io/@seojun/post' },
        ],
        page: { nextCursor: null, hasMore: false, total: 4 },
      }),
    )
    const rows = (await feed.load(0)).rows
    expect(rows.map((r) => r.sourceUrl)).toEqual(['https://careers.example.com/1', '', '', 'https://velog.io/@seojun/post'])
    expect(calls.map((c) => new URL(c.url).pathname)).toEqual(['/api/v1/applications'])
  })

  test('reading the same epoch again makes no request, a new epoch reads the list again', async () => {
    const { feed, calls } = setup(pages)
    await feed.load(0)
    await feed.load(0)
    expect(calls).toHaveLength(1)
    const view = await feed.load(1)
    expect(view.rows.map((r) => r.id)).toEqual(['1'])
    expect(calls).toHaveLength(2)
  })

  test('a new epoch reads as many pages as had been scrolled, so coming back does not cut the list to its first page', async () => {
    const { feed, calls } = setup(pages)
    await feed.load(0)
    await feed.more(0)
    const view = await feed.load(1)
    expect(view.rows.map((r) => r.id)).toEqual(['1', '3'])
    expect(view.hasMore).toBe(false)
    expect(calls).toHaveLength(4)
  })

  test('a refresh stops when the server repeats a cursor or sends an empty page', async () => {
    let loop = false
    const { feed } = setup((call) =>
      loop && call.url.includes('cursor=c1') ? json(200, { data: [], page: { nextCursor: 'c1', hasMore: true, total: 9 } }) : pages(call),
    )
    await feed.load(0)
    await feed.more(0)
    loop = true
    expect((await feed.load(1)).rows.map((r) => r.id)).toEqual(['1'])
  })

  test('a next page read before the list was read again is not added to the new list', async () => {
    let release: () => void = () => {}
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    let held = false
    const { feed } = setup(async (call) => {
      if (call.url.includes('cursor=c1') && !held) {
        held = true
        await gate
      }
      return pages(call)
    })
    await feed.load(0)
    const more = feed.more(0)
    const view = await feed.load(1)
    release()
    await more
    expect(view.rows.map((r) => r.id)).toEqual(['1'])
    const after = await feed.load(1)
    expect(after.rows.map((r) => r.id)).toEqual(['1'])
    expect(after.hasMore).toBe(true)
  })

  test('a failed first read keeps the old list and the next read retries', async () => {
    let fail = true
    const { feed, calls } = setup((call) => (fail ? json(500, { error: { code: 'X', message: 'down' } }) : pages(call)))
    await expect(feed.load(0)).rejects.toThrow()
    fail = false
    expect((await feed.load(0)).rows).toHaveLength(1)
    expect(calls).toHaveLength(2)
  })

  test('an empty list has no rows and no more pages', async () => {
    const { feed } = setup(() => json(200, { data: [], page: { nextCursor: null, hasMore: false } }))
    expect(await feed.load(0)).toMatchObject({ epoch: 0, rows: [], total: 0, hasMore: false, jobsAppUrl: 'push://jobs' })
  })
})

describe('applications feed and the session', () => {
  test('clear drops the list so the next load asks the server again', async () => {
    const { feed, calls } = setup(pages)
    await feed.load(1)
    feed.clear()
    await feed.load(1)
    expect(calls).toHaveLength(2)
  })
})

describe('applications feed racing a sign-out', () => {
  test('a reply that started before clear is not kept for the next person', async () => {
    let release: () => void = () => {}
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    let first = true
    const { feed, calls } = setup(async () => {
      if (first) {
        first = false
        await gate
        return json(200, { data: [app('old', 'APPLIED')], page: { nextCursor: null, hasMore: false, total: 1 } })
      }
      return json(200, { data: [app('new', 'APPLIED')], page: { nextCursor: null, hasMore: false, total: 1 } })
    })
    const pending = feed.load(1)
    feed.clear()
    release()
    expect((await pending).rows.map((r) => r.id)).toEqual(['new'])
    expect((await feed.load(1)).rows.map((r) => r.id)).toEqual(['new'])
    expect(calls).toHaveLength(2)
  })

  test('a next page that started before clear is dropped', async () => {
    let release: () => void = () => {}
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const { feed } = setup(async (call) => {
      if (!call.url.includes('cursor=c1')) return pages(call)
      await gate
      return pages(call)
    })
    await feed.load(1)
    const more = feed.more(1)
    feed.clear()
    release()
    await more
    expect((await feed.load(1)).rows.map((r) => r.id)).toEqual(['1'])
  })
})
