import { expect, test } from 'bun:test'
import { memoryFs, memoryStore } from '../tests/fakes'
import type { ExactInit } from './api/client'
import { SESSION_SECRET } from './auth/session-store'
import { apiPathOf, createFiles, UnsupportedDownload } from './files'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'

const setup = (reply: (url: string) => Response = () => new Response(null, { status: 200 })) => {
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: Date.now() + 600_000 }) })
  const sent: { url: string; init: ExactInit }[] = []
  const fetch = async (url: string, init: ExactInit) => {
    sent.push({ url, init })
    return reply(url)
  }
  const { api } = createServices({ store, baseUrl: BASE, fetch, now: () => Date.now() })
  const fs = memoryFs()
  let n = 0
  const files = createFiles({ api, apiBase: BASE, nextId: () => String(++n) })
  return { sent, fs, files: { save: (t: Parameters<typeof files.save>[1]) => files.save(fs, t) } }
}

test('a downloadUrl resolves under the API, relative or absolute, and nowhere else', () => {
  expect(apiPathOf('/conversations/c1/artifacts/a.pdf?v=2', BASE)).toEqual({ path: 'conversations/c1/artifacts/a.pdf', query: { v: '2' } })
  expect(apiPathOf('https://api.test/api/v1/conversations/c1/artifacts/a.pdf', BASE).path).toBe('conversations/c1/artifacts/a.pdf')
  expect(() => apiPathOf('https://cdn.example/a.pdf', BASE)).toThrow(UnsupportedDownload)
  expect(() => apiPathOf('https://api.test/other/a.pdf', BASE)).toThrow(UnsupportedDownload)
})

test('each kind downloads into its own share folder with exactBodyTo and the bearer token', async () => {
  const { sent, files } = setup((url) =>
    url.endsWith('/documents/d1')
      ? new Response(JSON.stringify({ data: { title: '경력기술서', finalizedVersionId: null, latestVersionId: 'v3' } }), { status: 200 })
      : new Response(null, { status: 200 }),
  )
  expect(await files.save({ kind: 'artifact', url: '/conversations/c1/artifacts/r.pdf', name: 'r.pdf' })).toEqual({
    path: 'app:/cache/share/1/r.pdf',
    name: 'r.pdf',
  })
  expect(await files.save({ kind: 'source', id: 's 1', name: '이력서.docx' })).toEqual({ path: 'app:/cache/share/2/이력서.docx', name: '이력서.docx' })
  expect(await files.save({ kind: 'profile', name: '채영', photo: true })).toEqual({ path: 'app:/cache/share/3/채영.pdf', name: '채영.pdf' })
  expect(await files.save({ kind: 'document', id: 'd1', name: '' })).toEqual({ path: 'app:/cache/share/4/경력기술서.pdf', name: '경력기술서.pdf' })
  expect(sent.map((s) => [s.url, s.init.exactBodyTo ?? null])).toEqual([
    [`${BASE}/conversations/c1/artifacts/r.pdf`, 'app:/cache/share/1/r.pdf'],
    [`${BASE}/sources/s%201/content`, 'app:/cache/share/2/이력서.docx'],
    [`${BASE}/me/profile/pdf?photo=1`, 'app:/cache/share/3/채영.pdf'],
    [`${BASE}/documents/d1`, null],
    [`${BASE}/documents/d1/versions/v3/export?format=PDF`, 'app:/cache/share/4/경력기술서.pdf'],
  ])
  expect(sent.map((s) => (s.init.headers as Record<string, string>).Authorization)).toEqual(Array(5).fill('Bearer t'))
})

test('a refused download keeps its server code, and an unfinished document has nothing to export', async () => {
  const { files } = setup((url) =>
    url.includes('/export')
      ? new Response(JSON.stringify({ error: { code: 'DOCUMENT_NOT_FINALIZED', message: 'no' } }), { status: 409 })
      : new Response(JSON.stringify({ data: { title: 't', finalizedVersionId: 'v1', latestVersionId: 'v1' } }), { status: 200 }),
  )
  await expect(files.save({ kind: 'document', id: 'd1', name: 'a' })).rejects.toMatchObject({ failure: { code: 'DOCUMENT_NOT_FINALIZED' } })
  const empty = setup(() => new Response(JSON.stringify({ data: { title: 't', finalizedVersionId: null, latestVersionId: null } }), { status: 200 }))
  await expect(empty.files.save({ kind: 'document', id: 'd1', name: 'a' })).rejects.toBeInstanceOf(UnsupportedDownload)
})
