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
  test('a file is its name without the extension; the draft is not read with it', async () => {
    const { docs, calls } = setup(() => json(200, { data: { id: 'f1', fileName: '서준_이력서.pdf', mimeType: 'application/pdf', size: 1, status: 'READY' } }))
    expect(await sources.docView(docs, 'file', 'f1', '')).toMatchObject({ found: true, title: '서준_이력서', fileName: '서준_이력서.pdf' })
    expect(calls.map((c) => c.url.replace(BASE, ''))).toEqual(['/sources/f1'])
  })

  test('a Push document reads its body, its name, and whether its job is still running', async () => {
    const content = {
      type: 'doc',
      content: [
        { type: 'heading', content: [{ type: 'text', text: '소개' }] },
        { type: 'paragraph', content: [{ type: 'text', text: '백엔드 개발자예요' }] },
        { type: 'heading', content: [{ type: 'text', text: '경력' }] },
        { type: 'listItem', content: [{ type: 'text', text: '모아페이 | 백엔드 | 2021-03-01 | | 결제' }] },
        { type: 'heading', content: [{ type: 'text', text: '기술 스택' }] },
        { type: 'paragraph', content: [{ type: 'text', text: 'Go, SQL' }] },
      ],
    }
    const run = (status: string) =>
      setup((_m, path) =>
        path === '/documents/d1'
          ? json(200, { data: { ...head, applicationId: 'a1' } })
          : path.startsWith('/documents/d1/versions')
            ? json(200, { data: [{ content }] })
            : path === '/me/profile'
              ? json(200, { data: { displayName: '김서준', headline: '서버 개발자', avatarUrl: '/files/me.png', jobCategory: 'dev', tenureYears: 3 } })
              : json(200, { data: { status } }),
      ).docs
    expect(await sources.docView(run('RUNNING'), 'document', 'd1', 'j1')).toMatchObject({
      found: true,
      hasPosting: true,
      making: true,
      name: '김서준',
      avatar: 'https://api.test/files/me.png',
      jobLine: '개발 · 3년차',
      headline: '서버 개발자',
      intro: '백엔드 개발자예요',
      careers: [{ company: '모아페이', role: '백엔드', period: '2021년 3월 – 현재', description: '결제', ended: false }],
      skills: ['Go', 'SQL'],
    })
    expect((await sources.docView(run('DONE'), 'document', 'd1', 'j1')).making).toBe(false)
    expect((await sources.docView(run('RUNNING'), 'document', 'd1', '')).making).toBe(false)
  })

  test('a Push document of a posting opens it in the Push app, then on the web', async () => {
    const { docs } = setup((_m, path) =>
      path === '/documents/d1'
        ? json(200, { data: { ...head, applicationId: 'a1' } })
        : path === '/applications/a1'
          ? json(200, { data: { id: 'a1', jobId: 'p1' } })
          : path.startsWith('/documents/d1/versions')
            ? json(200, { data: [] })
            : json(500, { error: { code: 'X', message: 'x' } }),
    )
    expect(await sources.docView(docs, 'document', 'd1', '')).toMatchObject({
      hasPosting: true,
      postingApp: 'push://postings/p1',
      postingWeb: 'https://push-fo-web.youngjoon568.workers.dev/postings/p1',
    })
  })

  test("a Push document opens its posting by the application's postingId, not the jobs row id", async () => {
    const { docs } = setup((_m, path) =>
      path === '/documents/d1'
        ? json(200, { data: { ...head, applicationId: 'a1' } })
        : path === '/applications/a1'
          ? json(200, { data: { id: 'a1', jobId: 'jobs-row', postingId: 'p9' } })
          : path.startsWith('/documents/d1/versions')
            ? json(200, { data: [] })
            : json(500, { error: { code: 'X', message: 'x' } }),
    )
    expect(await sources.docView(docs, 'document', 'd1', '')).toMatchObject({ postingApp: 'push://postings/p9' })
  })

  test("an application with no posting opens its job's original link in the browser, and has no 공고 보기 without one", async () => {
    const run = (job: unknown) =>
      setup((_m, path) =>
        path === '/documents/d1'
          ? json(200, { data: { ...head, applicationId: 'a1' } })
          : path === '/applications/a1'
            ? json(200, { data: { id: 'a1', jobId: 'jobs-row', postingId: null } })
            : path === '/jobs/jobs-row'
              ? json(200, { data: job })
              : json(404, { error: { code: 'NOT_FOUND', message: 'x' } }),
      ).docs
    expect(await sources.docView(run({ sourceUrl: 'https://careers.example.com/1' }), 'document', 'd1', '')).toMatchObject({
      hasPosting: true,
      postingApp: '',
      postingWeb: 'https://careers.example.com/1',
    })
    expect(await sources.docView(run({ sourceUrl: null }), 'document', 'd1', '')).toMatchObject({ postingApp: '', postingWeb: '' })
    expect(await sources.docView(run({ sourceUrl: 'javascript:alert(1)' }), 'document', 'd1', '')).toMatchObject({ postingWeb: '' })
  })

  test('a posting that cannot be read leaves the document with its posting actions but no link', async () => {
    const { docs } = setup((_m, path) =>
      path === '/documents/d1' ? json(200, { data: { ...head, applicationId: 'a1' } }) : json(404, { error: { code: 'NOT_FOUND', message: 'x' } }),
    )
    expect(await sources.docView(docs, 'document', 'd1', '')).toMatchObject({ hasPosting: true, postingApp: '', postingWeb: '' })
  })

  test('a Push document whose version, profile or job the server cannot give still opens, empty and not waiting', async () => {
    const { docs } = setup((_m, path) => (path === '/documents/d1' ? json(200, { data: head }) : json(404, { error: { code: 'NOT_FOUND', message: 'x' } })))
    expect(await sources.docView(docs, 'document', 'd1', 'j1')).toMatchObject({
      found: true,
      hasPosting: false,
      making: false,
      makeFailed: false,
      name: '',
      intro: '',
      careers: [],
    })
  })

  test('a job that ended without a body is not waited for and says it failed', async () => {
    const run = (status: string) => setup((_m, path) => (path === '/documents/d1' ? json(200, { data: head }) : json(200, { data: { status } }))).docs
    expect(await sources.docView(run('FAILED'), 'document', 'd1', 'j1')).toMatchObject({ making: false, makeFailed: true })
    expect(await sources.docView(run('DEAD'), 'document', 'd1', 'j1')).toMatchObject({ making: false, makeFailed: true })
    expect(await sources.docView(run('DONE'), 'document', 'd1', 'j1')).toMatchObject({ making: false, makeFailed: false })
  })

  test('a dropped connection or a server error is not "missing": the read fails so a poll keeps its page and a first read can be tried again', async () => {
    const unreachable = () => json(0, undefined)
    const broken = () => json(500, { error: { code: 'X', message: 'x' } })
    await expect(sources.docView(setup(unreachable).docs, 'document', 'd1', '')).rejects.toThrow()
    await expect(sources.docView(setup(broken).docs, 'file', 'f1', '')).rejects.toThrow()
    // The job read that fails is the one that must not end the polling by being taken for a settled job.
    const jobDown = setup((_m, path) => (path === '/documents/d1' ? json(200, { data: head }) : broken())).docs
    await expect(sources.docView(jobDown, 'document', 'd1', 'j1')).rejects.toThrow()
    // A version that failed to arrive is not an empty body: a poll that read DONE must not settle on nothing.
    const versionDown = setup((_m, path) =>
      path === '/documents/d1'
        ? json(200, { data: head })
        : path.startsWith('/documents/d1/versions')
          ? broken()
          : json(404, { error: { code: 'NOT_FOUND', message: 'x' } }),
    ).docs
    await expect(sources.docView(versionDown, 'document', 'd1', '')).rejects.toThrow()
    // The parts beside the head that do not decide the polling still leave only themselves out.
    const partsDown = setup((_m, path) =>
      path === '/documents/d1' ? json(200, { data: head }) : path.startsWith('/documents/d1/versions') ? json(200, { data: [] }) : broken(),
    ).docs
    expect(await sources.docView(partsDown, 'document', 'd1', '')).toMatchObject({ found: true, name: '', careers: [] })
  })

  test('an archived document and a failed read are not found', async () => {
    expect((await sources.docView(setup(() => json(200, { data: { ...head, status: 'ARCHIVED' } })).docs, 'document', 'd1', '')).found).toBe(false)
    expect((await sources.docView(setup(() => json(404, { error: { code: 'NOT_FOUND', message: 'x' } })).docs, 'file', 'f1', '')).found).toBe(false)
  })
})

describe('docPreview', () => {
  const draft = { displayName: '김서준', headline: '', tenureYears: 3, intro: '소개', careers: [], skills: ['Go'] }

  test('a readable draft is the paper', async () => {
    const paper = setup((_m, path) =>
      path.startsWith('/sources/f1/profile-draft') ? json(200, { data: draft }) : json(404, { error: { code: 'NOT_FOUND', message: 'x' } }),
    )
    expect(await sources.docPreview(paper.docs, 'file', 'f1')).toMatchObject({
      state: 'ready',
      preview: { has: true, name: '김서준', skills: 'Go' },
    })
  })

  test("the paper carries the file's page count and the profile's contact line; extras that fail are left out", async () => {
    const full = setup((_m, path) =>
      path.startsWith('/sources/f1/profile-draft')
        ? json(200, { data: draft })
        : path.startsWith('/materials/file/f1')
          ? json(200, { data: { pageCount: 2 } })
          : path.startsWith('/me/profile')
            ? json(200, { data: { displayName: '김서준', headline: '', contact: 'seojun@example.com' } })
            : json(200, {
                data: [
                  { kind: 'github', url: 'https://github.com/seojun' },
                  { kind: 'job', url: 'https://careers.example.com/1' },
                ],
              }),
    )
    expect(await sources.docPreview(full.docs, 'file', 'f1')).toMatchObject({
      state: 'ready',
      pageCount: 2,
      preview: { contact: 'seojun@example.com · github.com/seojun' },
    })
    const bare = setup((_m, path) =>
      path.startsWith('/sources/f1/profile-draft') ? json(200, { data: draft }) : json(500, { error: { code: 'X', message: 'x' } }),
    )
    expect(await sources.docPreview(bare.docs, 'file', 'f1')).toMatchObject({ state: 'ready', pageCount: 0, preview: { contact: '' } })
  })

  test('a file the server will not read is none; a failed read is failed and can be tried again', async () => {
    expect((await sources.docPreview(setup(() => json(422, { error: { code: 'X', message: 'x' } })).docs, 'file', 'f1')).state).toBe('none')
    expect((await sources.docPreview(setup(() => json(500, { error: { code: 'X', message: 'x' } })).docs, 'file', 'f1')).state).toBe('failed')
    expect((await sources.docPreview(setup(() => json(0, undefined)).docs, 'file', 'f1')).state).toBe('failed')
  })

  test('a Push document has no paper and reads nothing', async () => {
    const { docs, calls } = setup(() => json(200, { data: draft }))
    expect((await sources.docPreview(docs, 'document', 'd1')).state).toBe('none')
    expect(calls).toEqual([])
  })
})

describe('setBaseDoc', () => {
  test('posts base-profile and answers ok, or the words to show', async () => {
    let cleared = 0
    const ok = setup(() => json(200, { data: { documentId: 'd1' } }))
    expect(await sources.setBaseDoc(ok.docs, 'd1', () => cleared++)).toMatchObject({ ok: true })
    expect(cleared).toBe(1)
    expect(ok.calls[0]).toMatchObject({ method: 'POST', body: {} })
    expect(ok.calls[0]?.url).toBe(`${BASE}/documents/d1/base-profile`)
    expect(await sources.setBaseDoc(setup(() => json(500, { error: { code: 'X', message: 'x' } })).docs, 'd1', () => cleared++)).toMatchObject({
      ok: false,
      error: '기본 프로필로 바꾸지 못했어요',
    })
  })
})

describe('renameDoc', () => {
  test('a file keeps its extension; the new name goes to PATCH sources/:id', async () => {
    const { docs, calls } = setup((m, path) =>
      m === 'GET' ? json(200, { data: { id: 'f1', fileName: '옛.pdf', mimeType: '', size: 1, status: 'READY' } }) : json(200, { data: { id: path } }),
    )
    expect(await sources.renameDoc(docs, 'file', 'f1', '새')).toEqual({ ok: true, error: '', id: '', jobId: '' })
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
      jobId: '',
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
    expect(await sources.duplicateDoc(docs, 'd1')).toEqual({ ok: true, error: '', id: 'd2', jobId: '' })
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
    expect(await sources.duplicateDoc(docs, 'd1')).toEqual({ ok: false, error: '서류를 복제하지 못했어요', id: '', jobId: '' })
    expect(calls.at(-1)?.url.replace(BASE, '')).toBe('/documents/d2/archive')
  })
})

describe('convertDoc', () => {
  test('answers the id of the profile document it made', async () => {
    const { docs, calls } = setup(() => json(200, { data: { documentId: 'd9', jobId: 'j1' } }))
    expect(await sources.convertDoc(docs, 'f1')).toEqual({ ok: true, error: '', id: 'd9', jobId: 'j1' })
    expect(calls[0]).toMatchObject({ method: 'POST', body: {} })
    expect(calls[0]?.url).toBe(`${BASE}/documents/f1/profile`)
  })

  test('a reply without a document, or a failure, is the failure words', async () => {
    expect((await sources.convertDoc(setup(() => json(200, { data: {} })).docs, 'f1')).error).toBe('지원용 프로필을 만들지 못했어요')
    expect((await sources.convertDoc(setup(() => json(500, { error: { code: 'X', message: 'x' } })).docs, 'f1')).ok).toBe(false)
  })
})
