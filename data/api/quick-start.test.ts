import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'
import { createQuickStartApi } from './quick-start'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const DOC = { id: 'd1', fileName: '이력서.pdf', size: 1000, createdAt: '2026-12-01T00:00:00Z' }

describe('quick start api', () => {
  test('the document list is the uploaded files, as fo-mobile reads it, and the hub id is one HUB_PROFILE document', async () => {
    const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) })
    const server = fakeServer(() => json(200, { data: [DOC], page: { nextCursor: null, hasMore: false } }))
    const { api } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
    const quick = createQuickStartApi(api)
    expect(await quick.documents()).toEqual([DOC])
    expect(await quick.hubDocumentId()).toBe('d1')
    expect(server.calls.map((c) => c.url)).toEqual([`${BASE}/sources?kind=UPLOAD&limit=100`, `${BASE}/documents?kind=HUB_PROFILE&limit=1`])
  })

  test('the @ list reads the saved links as fo-mobile does, a hundred at most', async () => {
    const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) })
    const link = { id: 'l1', title: '깃허브', url: 'https://github.com/me', kind: 'github' as const }
    const server = fakeServer(() => json(200, { data: [link], page: { nextCursor: null, hasMore: false } }))
    const { api } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
    expect(await createQuickStartApi(api).links()).toEqual([link])
    expect(server.calls.map((c) => c.url)).toEqual([`${BASE}/me/links?limit=100`])
  })
})
