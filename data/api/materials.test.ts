import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'
import { createMaterialsApi } from './materials'

const BASE = 'https://api.test/api/v1'
const store = () => memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: 9_999_999 }) })

const setup = (status = 200, body: unknown = { data: 'ok' }) => {
  const server = fakeServer(() => json(status, body))
  const { api } = createServices({ store: store(), baseUrl: BASE, fetch: server.fetch, now: () => 1 })
  return { ...server, materials: createMaterialsApi(api) }
}

describe('materials api', () => {
  test('list sends tab, q, bot and cursor as the query', async () => {
    const { materials, calls } = setup()
    await materials.list({ tab: 'doc', q: '토스', bot: 'push', cursor: 'c1' })
    expect(calls[0]?.method).toBe('GET')
    expect(decodeURIComponent(calls[0]?.url ?? '')).toBe(`${BASE}/materials?tab=doc&q=토스&bot=push&cursor=c1`)
  })

  test('get, remove and restore address materials/:kind/:id', async () => {
    const { materials, calls } = setup()
    await materials.get('file', 'f1')
    await materials.remove('link', 'l1')
    await materials.restore('posting', 'p1')
    expect(calls.map((c) => [c.method, c.url.replace(BASE, '')])).toEqual([
      ['GET', '/materials/file/f1'],
      ['DELETE', '/materials/link/l1'],
      ['POST', '/materials/posting/p1/restore'],
    ])
  })

  test('addLink posts the url, kind and aiRead to me/links', async () => {
    const { materials, calls } = setup()
    await materials.addLink({ url: 'https://seojun.dev', kind: 'blog', aiRead: true })
    expect(calls[0]).toMatchObject({ method: 'POST', body: { url: 'https://seojun.dev', kind: 'blog', aiRead: true } })
    expect(calls[0]?.url).toBe(`${BASE}/me/links`)
  })

  test('a cited material answers 409 as a conflict failure', async () => {
    const { materials } = setup(409, { error: { code: 'CITED', message: 'cited' } })
    const error = await materials.remove('file', 'f1').catch((e: unknown) => e)
    expect(error).toMatchObject({ failure: { kind: 'conflict', status: 409 } })
  })
})

describe('materials api paging', () => {
  test('a section tab follows nextCursor for the requested pages and merges items', async () => {
    const section = (items: string[], nextCursor: string | null) => ({ section: 'doc', items: items.map((id) => ({ kind: 'link', id })), nextCursor })
    const server = fakeServer(({ url }) =>
      json(200, { data: { counts: { doc: 3, bookmark: 0, link: 0 }, sections: [url.includes('cursor=c1') ? section(['b'], null) : section(['a'], 'c1')] } }),
    )
    const { api } = createServices({ store: store(), baseUrl: BASE, fetch: server.fetch, now: () => 1 })
    const merged = await createMaterialsApi(api).pages({ tab: 'doc' }, 3)
    expect(merged?.sections[0]?.items.map((m) => m.id)).toEqual(['a', 'b'])
    expect(merged?.sections[0]?.nextCursor).toBeNull()
    expect(server.calls).toHaveLength(2)
  })

  test('the all tab loads one page', async () => {
    const server = fakeServer(() =>
      json(200, { data: { counts: { doc: 0, bookmark: 0, link: 0 }, sections: [{ section: 'doc', items: [], nextCursor: 'x' }] } }),
    )
    const { api } = createServices({ store: store(), baseUrl: BASE, fetch: server.fetch, now: () => 1 })
    await createMaterialsApi(api).pages({ tab: 'all' }, 3)
    expect(server.calls).toHaveLength(1)
  })
})
