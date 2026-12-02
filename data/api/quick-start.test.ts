import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'
import { createQuickStartApi } from './quick-start'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000

describe('quick start api', () => {
  test('the document list is the uploaded files, as fo-mobile reads it, and the hub id is one HUB_PROFILE document', async () => {
    const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) })
    const server = fakeServer(() => json(200, { data: [{ id: 'd1', fileName: '이력서.pdf' }], page: { nextCursor: null, hasMore: false } }))
    const { api } = createServices({ store, baseUrl: BASE, fetch: server.fetch, now: () => NOW })
    const quick = createQuickStartApi(api)
    expect(await quick.documents()).toEqual([{ id: 'd1', fileName: '이력서.pdf' }])
    expect(await quick.hubDocumentId()).toBe('d1')
    expect(server.calls.map((c) => c.url)).toEqual([`${BASE}/sources?kind=UPLOAD&limit=100`, `${BASE}/documents?kind=HUB_PROFILE&limit=1`])
  })
})
