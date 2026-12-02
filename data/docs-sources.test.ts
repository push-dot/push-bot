import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../tests/fakes'
import { createDocsApi } from './api/docs'
import { SESSION_SECRET } from './auth/session-store'
import { createDocsSources } from './docs-sources'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'
const store = () => memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: 9_999_999 }) })
const sources = createDocsSources()

const setup = (route: (method: string, path: string, body: unknown) => Response) => {
  const server = fakeServer((req) => route(req.method, req.url.replace(BASE, ''), req.body))
  const { api } = createServices({ store: store(), baseUrl: BASE, fetch: server.fetch, now: () => 1 })
  return { ...server, docs: createDocsApi(api) }
}

const head = { id: 'd1', revision: 4, status: 'ACTIVE', title: '기본 이력서', kind: 'RESUME', applicationId: null }

describe('docView', () => {
  test('a file is its name without the extension, with the draft as the preview', async () => {
    const { docs } = setup((_m, path) =>
      path === '/sources/f1'
        ? json(200, { data: { id: 'f1', fileName: '서준_이력서.pdf', mimeType: 'application/pdf', size: 1, status: 'READY' } })
        : json(200, { data: { displayName: '김서준', headline: '', tenureYears: 3, intro: '소개', careers: [], skills: ['Go'] } }),
    )
    const v = await sources.docView(docs, 'file', 'f1')
    expect(v).toMatchObject({ found: true, title: '서준_이력서', fileName: '서준_이력서.pdf', preview: { has: true, name: '김서준', skills: 'Go' } })
  })

  test('a draft that cannot be read leaves the file open without a preview', async () => {
    const { docs } = setup((_m, path) =>
      path === '/sources/f1'
        ? json(200, { data: { id: 'f1', fileName: 'a.pdf', mimeType: 'application/pdf', size: 1, status: 'READY' } })
        : json(500, { error: { code: 'X', message: 'x' } }),
    )
    expect(await sources.docView(docs, 'file', 'f1')).toMatchObject({ found: true, preview: { has: false } })
  })

  test('an archived document and a failed read are not found', async () => {
    expect((await sources.docView(setup(() => json(200, { data: { ...head, status: 'ARCHIVED' } })).docs, 'document', 'd1')).found).toBe(false)
    expect((await sources.docView(setup(() => json(404, { error: { code: 'NOT_FOUND', message: 'x' } })).docs, 'file', 'f1')).found).toBe(false)
  })
})

describe('renameDoc', () => {
  test('a file keeps its extension; the new name goes to PATCH sources/:id', async () => {
    const { docs, calls } = setup((m, path) =>
      m === 'GET' ? json(200, { data: { id: 'f1', fileName: '옛.pdf', mimeType: '', size: 1, status: 'READY' } }) : json(200, { data: { id: path } }),
    )
    expect(await sources.renameDoc(docs, 'file', 'f1', '새')).toEqual({ ok: true, error: '', id: '' })
    expect(calls.at(-1)).toMatchObject({ method: 'PATCH', body: { fileName: '새.pdf' } })
  })

  test('a document is renamed at the revision it read, and retried at the one the server names', async () => {
    let first = true
    const { docs, calls } = setup((m) => {
      if (m === 'GET') return json(200, { data: head })
      if (first) {
        first = false
        return json(409, { error: { code: 'REVISION_CONFLICT', message: 'x', details: { currentRevision: 5 } } })
      }
      return json(200, { data: head })
    })
    expect((await sources.renameDoc(docs, 'document', 'd1', '새 이력서')).ok).toBe(true)
    expect(calls.filter((c) => c.method === 'PATCH').map((c) => c.body)).toEqual([
      { expectedRevision: 4, title: '새 이력서' },
      { expectedRevision: 5, title: '새 이력서' },
    ])
  })

  test('a failed rename answers the words to show', async () => {
    expect(await sources.renameDoc(setup(() => json(500, { error: { code: 'X', message: 'x' } })).docs, 'document', 'd1', 'a')).toEqual({
      ok: false,
      error: '서류 이름을 바꾸지 못했어요',
      id: '',
    })
  })
})

describe('duplicateDoc', () => {
  test('copies the head and the latest version into a new document', async () => {
    const { docs, calls } = setup((m, path) => {
      if (m === 'GET' && path === '/documents/d1') return json(200, { data: head })
      if (m === 'GET') return json(200, { data: [{ content: { a: 1 }, blocks: [{ id: 'b', text: 't' }] }] })
      if (path === '/documents') return json(200, { data: { ...head, id: 'd2', revision: 1 } })
      return json(200, { data: {} })
    })
    expect(await sources.duplicateDoc(docs, 'd1')).toEqual({ ok: true, error: '', id: 'd2' })
    expect(calls.filter((c) => c.method === 'POST').map((c) => [c.url.replace(BASE, ''), c.body])).toEqual([
      ['/documents', { applicationId: null, title: '기본 이력서 사본', kind: 'RESUME', template: 'SIMPLE', language: 'ko' }],
      ['/documents/d2/versions', { expectedRevision: 1, content: { a: 1 }, blocks: [{ id: 'b', text: 't' }] }],
    ])
  })

  test('a copy whose version fails is archived and reported', async () => {
    const { docs, calls } = setup((m, path) => {
      if (m === 'GET' && path === '/documents/d1') return json(200, { data: head })
      if (m === 'GET') return json(200, { data: [{ content: { a: 1 } }] })
      if (path === '/documents') return json(200, { data: { ...head, id: 'd2', revision: 1 } })
      if (path.endsWith('/versions')) return json(500, { error: { code: 'X', message: 'x' } })
      return json(200, { data: {} })
    })
    expect(await sources.duplicateDoc(docs, 'd1')).toEqual({ ok: false, error: '서류를 복제하지 못했어요', id: '' })
    expect(calls.at(-1)?.url.replace(BASE, '')).toBe('/documents/d2/archive')
  })
})

describe('convertDoc', () => {
  test('answers the id of the profile document it made', async () => {
    const { docs, calls } = setup(() => json(200, { data: { documentId: 'd9', jobId: 'j1' } }))
    expect(await sources.convertDoc(docs, 'f1')).toEqual({ ok: true, error: '', id: 'd9' })
    expect(calls[0]).toMatchObject({ method: 'POST', body: {} })
    expect(calls[0]?.url).toBe(`${BASE}/documents/f1/profile`)
  })

  test('a reply without a document, or a failure, is the failure words', async () => {
    expect((await sources.convertDoc(setup(() => json(200, { data: {} })).docs, 'f1')).error).toBe('지원용 프로필을 만들지 못했어요')
    expect((await sources.convertDoc(setup(() => json(500, { error: { code: 'X', message: 'x' } })).docs, 'f1')).ok).toBe(false)
  })
})
