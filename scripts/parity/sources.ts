import { writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createDocsApi } from '../../data/api/docs'
import { createMaterialsApi } from '../../data/api/materials'
import { createApplicationsFeed } from '../../data/applications-feed'
import { SESSION_SECRET } from '../../data/auth/session-store'
import { createDocsSources } from '../../data/docs-sources'
import { createFiles, type ShareTarget } from '../../data/files'
import { createMaterialsFeed } from '../../data/materials-feed'
import { createMaterialsSources } from '../../data/materials-sources'
import { createServices } from '../../data/services'
import { titleInfo } from '../../domain/docs'
import { DomainError } from '../../domain/errors'
import { type ShareKind, shareErrorOf } from '../../domain/files'
import { linkDraft } from '../../domain/materials'
import { json, memoryFs, memoryStore } from '../../tests/fakes'

export const BASE = 'https://api.test/api/v1'
export const NOW = Date.UTC(2026, 10, 9, 3, 0, 0)
export const ZONE = 'Asia/Seoul'

type Route = { method: string; path: string; status: number; body: unknown; times?: number }
type Call = { source: string; args: unknown[] }
type Feature = 'materials' | 'applications' | 'files'
export type Scenario = { name: string; feature: Feature; routes: Route[]; calls: Call[] }
type Sent = { method: string; path: string; authorization: string | null; body: unknown; bodyTo: string | null }
export type Recorded = Scenario & { now: number; requests: Sent[]; answers: unknown[] }

const ok = (method: string, path: string, data: unknown, status = 200): Route => ({ method, path, status, body: data === undefined ? null : { data } })
const list = (path: string, data: unknown[], page: unknown): Route => ({ method: 'GET', path, status: 200, body: { data, page } })
const refused = (method: string, path: string, status: number, code: string, details: unknown = null, times?: number): Route => ({
  method,
  path,
  status,
  body: { error: { code, message: code, details } },
  times,
})
const call = (source: string, ...args: unknown[]): Call => ({ source, args })

const by = { id: 'b1', kind: 'company', displayName: '토스 Bot', color: 'blue' }
const file = (id: string, updatedAt = '2026-11-08T05:30:00Z') => ({
  kind: 'file',
  id,
  title: `${id}_이력서.pdf`,
  mimeType: 'application/pdf',
  size: 1_234_567,
  pageCount: 2,
  origin: 'AI',
  createdBy: by,
  updatedAt,
})
const posting = (id: string, deadline: string | null) => ({
  kind: 'posting',
  id,
  title: '백엔드 엔지니어',
  company: '토스',
  deadline,
  closed: false,
  careerMin: 3,
  careerMax: 5,
  employmentType: 'full_time',
  location: '서울',
  bookmarkedAt: '2026-11-08T16:10:00Z',
})
const link = (id: string) => ({
  kind: 'link',
  id,
  title: '기술 블로그',
  url: 'https://velog.io/@seojun',
  host: 'velog.io',
  linkKind: 'blog',
  addedAt: '2026-11-08T23:50:00Z',
  lastCheckedAt: null,
  lastCheckOk: null,
})
const page = (section: string, items: unknown[], nextCursor: string | null, counts = { doc: 3, bookmark: 1, link: 1 }) => ({
  counts,
  sections: [{ section, items, nextCursor }],
})
const head = { id: 'd1', revision: 4, status: 'ACTIVE', title: '기본 이력서', kind: 'RESUME', applicationId: 'a1', template: null, language: null }
const content = {
  type: 'doc',
  content: [
    { type: 'heading', content: [{ type: 'text', text: '소개' }] },
    { type: 'paragraph', content: [{ type: 'text', text: '백엔드 개발자예요' }] },
    { type: 'heading', content: [{ type: 'text', text: '경력' }] },
    { type: 'listItem', content: [{ type: 'text', text: '모아페이 | 백엔드 | 2021-03-01 | | 결제' }] },
  ],
}
const application = (id: string, stage: string, appliedAt: string | null, extra: object = {}) => ({
  id,
  jobId: `job-${id}`,
  company: '푸시',
  title: `공고 ${id}`,
  stage,
  appliedAt,
  createdAt: '2026-10-01T00:00:00Z',
  ...extra,
})

export const scenarios: Scenario[] = [
  {
    name: 'materials-pages',
    feature: 'materials',
    routes: [
      ok('GET', '/materials?tab=doc&cursor=c1', page('doc', [file('f3', '2026-11-09T01:00:00Z')], null)),
      ok('GET', '/materials?tab=doc', page('doc', [file('f1'), file('f2', '2025-12-31T15:30:00Z')], 'c1')),
      ok('GET', '/materials?tab=all', {
        counts: { doc: 1, bookmark: 2, link: 1 },
        sections: [
          { section: 'doc', items: [file('f1')], nextCursor: null },
          { section: 'bookmark', items: [posting('p1', '2026-11-12'), posting('p2', null)], nextCursor: 'c9' },
          { section: 'link', items: [link('l1')], nextCursor: null },
        ],
      }),
      ok('GET', '/materials?tab=bookmark', page('bookmark', [], null, { doc: 0, bookmark: 0, link: 0 })),
      ok('GET', '/materials?tab=link&q=%ED%86%A0%EC%8A%A4', page('link', [], null, { doc: 0, bookmark: 0, link: 0 })),
      refused('GET', '/materials?tab=link', 503, 'DOWN'),
    ],
    calls: [
      call('materials', 'doc', '', 1),
      call('moreMaterials', 'doc', '', 1),
      call('materials', 'doc', '', 1),
      call('moreMaterials', 'doc', '', 1),
      call('materials', 'all', '', 1),
      call('moreMaterials', 'all', '', 1),
      call('materials', 'bookmark', '', 1),
      call('materials', 'link', ' 토스 ', 1),
      call('materials', 'link', '', 1),
    ],
  },
  {
    name: 'materials-malformed',
    feature: 'materials',
    routes: [
      ok('GET', '/materials?tab=doc', page('doc', [file('f1')], 'c1')),
      { method: 'GET', path: '/materials?tab=doc&cursor=c1', status: 200, body: { data: {} } },
      { method: 'GET', path: '/materials?tab=link', status: 200, body: { data: null } },
      ok('GET', '/materials?tab=bookmark', { counts: { doc: 0, bookmark: 0, link: 0 }, sections: [{ section: 'bookmark', items: null, nextCursor: null }] }),
    ],
    calls: [
      call('materials', 'doc', '', 1),
      call('moreMaterials', 'doc', '', 1),
      call('materials', 'doc', '', 1),
      call('materials', 'link', '', 1),
      call('materials', 'bookmark', '', 1),
    ],
  },
  {
    name: 'material-detail',
    feature: 'materials',
    routes: [
      ok('GET', '/materials/file/f1', { ...file('f1'), usedBy: [by, { id: 'push', kind: 'push', displayName: 'Push', color: null }] }),
      ok('GET', '/materials/posting/p%201', { ...posting('p 1', '2026-11-12'), usedBy: [] }),
      ok('GET', '/materials/link/l1', { ...link('l1'), usedBy: [] }),
      refused('GET', '/materials/document/d9', 404, 'NOT_FOUND'),
    ],
    calls: [
      call('materialDetail', 'file', 'f1'),
      call('materialDetail', 'posting', 'p 1'),
      call('materialDetail', 'link', 'l1'),
      call('materialDetail', 'document', 'd9'),
    ],
  },
  {
    name: 'material-writes',
    feature: 'materials',
    routes: [
      ok('DELETE', '/materials/file/f1', undefined, 204),
      refused('DELETE', '/materials/file/f2', 409, 'CITED'),
      refused('DELETE', '/materials/link/l1', 500, 'X'),
      ok('POST', '/materials/file/f1/restore', {}),
      refused('POST', '/materials/link/l1/restore', 500, 'X'),
      ok('POST', '/me/links', { id: 'l2' }, 201),
    ],
    calls: [
      call('removeMaterial', 'file', 'f1', '이력서.pdf'),
      call('removeMaterial', 'file', 'f2', '경력기술서'),
      call('removeMaterial', 'link', 'l1', '블로그'),
      call('restoreMaterial', 'file', 'f1'),
      call('restoreMaterial', 'link', 'l1'),
      call('addLink', 'https://velog.io/@seojun', 'blog'),
      call('addLink', 'https://seojun.dev', ''),
      call('linkDraft', 'github.com/octocat', ''),
      call('linkDraft', 'seojun.dev', 'portfolio'),
      call('titleInfo', '  새 이력서  '),
    ],
  },
  {
    name: 'bot-choices',
    feature: 'materials',
    routes: [
      list(
        '/bots',
        [
          { id: 'b0', kind: 'push', displayName: 'Push', color: null },
          { id: 'b1', kind: 'company', displayName: '토스 Bot', color: 'violet' },
          { id: 'b2', kind: 'company', displayName: '당근 Bot', color: null },
        ],
        { hasMore: false, nextCursor: null },
      ),
    ],
    calls: [call('botChoices')],
  },
  {
    name: 'doc-view',
    feature: 'materials',
    routes: [
      ok('GET', '/sources/f1', { id: 'f1', fileName: '서준_이력서.pdf', mimeType: 'application/pdf', size: 1, status: 'READY' }),
      ok('GET', '/documents/d1', head),
      ok('GET', '/documents/d1/versions?limit=1', [{ content, blocks: [{ id: 'b1', text: 'x' }] }]),
      ok('GET', '/me/profile', { displayName: '김서준', headline: '서버 개발자', avatarUrl: '/files/me.png', jobCategory: 'dev', tenureYears: 3 }),
      ok('GET', '/ai/jobs/j1', { status: 'RUNNING' }),
      ok('GET', '/applications/a1', { id: 'a1', jobId: 'jobs-row', postingId: 'p9' }),
      ok('GET', '/documents/d2', { ...head, id: 'd2', status: 'ARCHIVED' }),
      ok('GET', '/documents/d3', { ...head, id: 'd3', applicationId: null }),
      refused('GET', '/documents/d3/versions?limit=1', 500, 'X'),
    ],
    calls: [
      call('docView', 'file', 'f1', ''),
      call('docView', 'document', 'd1', 'j1'),
      call('docView', 'document', 'd2', ''),
      call('docView', 'document', 'd3', ''),
      call('docName', 'file', 'f1'),
      call('docName', 'document', 'd1'),
      call('docName', 'document', 'd2'),
      call('docName', 'document', 'd404'),
    ],
  },
  {
    name: 'doc-preview',
    feature: 'materials',
    routes: [
      ok('GET', '/sources/f1/profile-draft', {
        displayName: '김서준',
        headline: '서버 개발자',
        tenureYears: 3,
        intro: '소개',
        careers: [{ company: '모아페이', title: '백엔드', start: '2021-03', end: '' }],
        skills: ['Go', 'SQL'],
      }),
      ok('GET', '/materials/file/f1', { ...file('f1'), usedBy: [] }),
      ok('GET', '/me/profile', { displayName: '김서준', headline: '', contact: ' seojun@example.com ' }),
      ok('GET', '/me/links', [
        { kind: 'job', url: 'https://careers.example.com/1' },
        { kind: 'portfolio', url: 'https://www.seojun.dev/' },
      ]),
      refused('GET', '/sources/f2/profile-draft', 422, 'UNREADABLE'),
      refused('GET', '/sources/f3/profile-draft', 500, 'X'),
    ],
    calls: [call('docPreview', 'file', 'f1'), call('docPreview', 'file', 'f2'), call('docPreview', 'file', 'f3'), call('docPreview', 'document', 'd1')],
  },
  {
    name: 'doc-writes',
    feature: 'materials',
    routes: [
      ok('POST', '/documents/d1/base-profile', { documentId: 'd1' }),
      refused('POST', '/documents/d2/base-profile', 500, 'X'),
      ok('GET', '/sources/f1', { id: 'f1', fileName: '옛 이력서.PDF', mimeType: '', size: 1, status: 'READY' }),
      ok('PATCH', '/sources/f1', { id: 'f1' }),
      ok('GET', '/documents/d1', head),
      refused('PATCH', '/documents/d1', 409, 'REVISION_CONFLICT', { currentRevision: 5 }, 1),
      ok('PATCH', '/documents/d1', head),
      ok('GET', '/documents/d1/versions?limit=1', [{ content: { a: 1 }, blocks: [{ id: 'b', text: 't', evidenceRefs: ['e1'] }] }]),
      ok('POST', '/documents', { ...head, id: 'd2', revision: 1 }, 201),
      ok('POST', '/documents/d2/versions', {}, 201),
      ok('POST', '/documents/f1/profile', { documentId: 'd9', jobId: 'j1' }),
      ok('POST', '/documents/f2/profile', {}),
    ],
    calls: [
      call('setBaseDoc', 'd1'),
      call('setBaseDoc', 'd2'),
      call('renameDoc', 'file', 'f1', '새 이력서'),
      call('renameDoc', 'document', 'd1', '새 이력서'),
      call('duplicateDoc', 'd1'),
      call('convertDoc', 'f1'),
      call('convertDoc', 'f2'),
    ],
  },
  {
    name: 'duplicate-archived-on-failure',
    feature: 'materials',
    routes: [
      ok('GET', '/documents/d1', head),
      ok('GET', '/documents/d1/versions?limit=1', [{ content: { a: 1 } }]),
      ok('POST', '/documents', { ...head, id: 'd2', revision: 1 }, 201),
      refused('POST', '/documents/d2/versions', 500, 'X'),
      ok('POST', '/documents/d2/archive', {}),
    ],
    calls: [call('duplicateDoc', 'd1')],
  },
  {
    name: 'applications-pages',
    feature: 'applications',
    routes: [
      list('/applications?limit=50&applied=true&cursor=c1', [application('3', 'OFFER', '2026-11-01T00:00:00Z')], {
        nextCursor: null,
        hasMore: false,
        total: 3,
      }),
      list(
        '/applications?limit=50&applied=true',
        [
          application('1', 'APPLIED', '2026-10-14T00:00:00Z', { postingId: 'p 1' }),
          application('2', 'READY', null),
          application('4', 'INTERVIEW', null, { postingId: null, sourceUrl: 'https://careers.example.com/4' }),
        ],
        { nextCursor: 'c1', hasMore: true, total: 3 },
      ),
    ],
    calls: [call('applications', 0), call('moreApplications', 0), call('applications', 0), call('moreApplications', 0), call('applications', 1)],
  },
  {
    name: 'applications-malformed',
    feature: 'applications',
    routes: [
      { method: 'GET', path: '/applications?limit=50&applied=true', status: 200, body: { data: null, page: { nextCursor: null, hasMore: false, total: 0 } } },
      { method: 'GET', path: '/applications?limit=50&applied=true&cursor=x', status: 200, body: { data: [] } },
    ],
    calls: [call('applications', 0)],
  },
  {
    name: 'save-files',
    feature: 'files',
    routes: [
      ok('GET', '/conversations/c1/artifacts/r.pdf?v=2', undefined),
      ok('GET', '/sources/s%201/content', undefined),
      ok('GET', '/me/profile/pdf?photo=1', undefined),
      ok('GET', '/documents/d1', { title: '경력기술서', finalizedVersionId: null, latestVersionId: 'v3' }),
      ok('GET', '/documents/d1/versions/v3/export?format=PDF', undefined),
      ok('GET', '/documents/d2', { title: 't', finalizedVersionId: 'v1', latestVersionId: 'v2' }),
      refused('GET', '/documents/d2/versions/v1/export?format=PDF', 409, 'DOCUMENT_NOT_FINALIZED'),
      ok('GET', '/documents/d3', { title: 't', finalizedVersionId: null, latestVersionId: null }),
    ],
    calls: [
      call('saveFile', 'artifact', '/conversations/c1/artifacts/r.pdf?v=2', 'r.pdf', false),
      call('saveFile', 'source', 's 1', '이력서/최종.docx', false),
      call('saveFile', 'profile', '', '채영', true),
      call('saveFile', 'document', 'd1', '', false),
      call('saveFile', 'document', 'd2', 'a', false),
      call('saveFile', 'document', 'd3', 'a', false),
      call('saveFile', 'artifact', 'https://cdn.example/a.pdf', 'a.pdf', false),
    ],
  },
]

const routeOf = (routes: Route[]) => {
  const used = new Map<Route, number>()
  return (method: string, path: string) => {
    const route = routes.find((r) => r.method === method && r.path === path && (r.times === undefined || (used.get(r) ?? 0) < r.times))
    if (route) used.set(route, (used.get(route) ?? 0) + 1)
    return route ? json(route.status, route.body ?? undefined) : json(404, { error: { code: 'NOT_FOUND', message: 'NOT_FOUND' } })
  }
}

const failureOf = (error: unknown) =>
  error instanceof DomainError
    ? { error: { kind: error.failure.kind, status: error.failure.status, code: error.failure.code } }
    : { error: { kind: 'thrown', status: 0, code: '' } }

const shareTarget = (kind: string, ref: string, name: string, photo: boolean): ShareTarget =>
  kind === 'artifact' ? { kind, url: ref, name } : kind === 'profile' ? { kind, name, photo } : { kind: kind as 'source' | 'document', id: ref, name }

export const record = async (scenario: Scenario): Promise<Recorded> => {
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 }) })
  const route = routeOf(scenario.routes)
  const requests: Sent[] = []
  const fetch = async (url: string, init: RequestInit & { exactBodyTo?: string }) => {
    const path = url.replace(BASE, '')
    const headers = (init.headers ?? {}) as Record<string, string>
    const method = init.method ?? 'GET'
    const body = typeof init.body === 'string' ? JSON.parse(init.body) : null
    requests.push({ method, path, authorization: headers.Authorization ?? null, body, bodyTo: init.exactBodyTo ?? null })
    return route(method, path)
  }
  const now = () => new Date(NOW)
  const { api } = createServices({ store, baseUrl: BASE, fetch, now: () => NOW })
  const materialsApi = createMaterialsApi(api)
  const docsApi = createDocsApi(api)
  const feed = createMaterialsFeed(materialsApi, now)
  const materials = createMaterialsSources(now)
  const docs = createDocsSources()
  const applications = createApplicationsFeed(api)
  let count = 0
  const files = createFiles({ api, apiBase: BASE, nextId: () => `${NOW.toString(36)}${(count++).toString(36)}` })
  const fs = memoryFs()
  const run = async (c: Call): Promise<unknown> => {
    const [a, b, d, e] = c.args as [string, string, string, boolean]
    switch (c.source) {
      case 'materials':
        return feed.load(a, b, Number(d))
      case 'moreMaterials':
        return feed.more(a, b, Number(d))
      case 'materialDetail':
        return materials.materialDetail(materialsApi, a, b)
      case 'removeMaterial':
        return materials.removeMaterial(materialsApi, a, b, d)
      case 'restoreMaterial':
        return materials.restoreMaterial(materialsApi, a, b)
      case 'addLink':
        return materials.addLink(materialsApi, a, b)
      case 'linkDraft':
        return linkDraft(a, b)
      case 'titleInfo':
        return titleInfo(a)
      case 'botChoices':
        return materials.botChoices(materialsApi)
      case 'docView':
        return docs.docView(docsApi, a, b, d)
      case 'docName':
        return docs.docName(docsApi, a, b)
      case 'docPreview':
        return docs.docPreview(docsApi, a, b)
      case 'setBaseDoc':
        return docs.setBaseDoc(docsApi, a, feed.clear)
      case 'renameDoc':
        return docs.renameDoc(docsApi, a, b, d)
      case 'duplicateDoc':
        return docs.duplicateDoc(docsApi, a)
      case 'convertDoc':
        return docs.convertDoc(docsApi, a)
      case 'applications':
        return applications.load(Number(a))
      case 'moreApplications':
        return applications.more(Number(a))
      case 'saveFile':
        try {
          const saved = await files.save(fs, shareTarget(a, b, d, e))
          return { ok: true, path: saved.path, name: saved.name, errorTitle: '', errorBody: '' }
        } catch (error) {
          const notice = shareErrorOf(a as ShareKind, error instanceof DomainError ? error.failure.code : '')
          return { ok: false, path: '', name: d, errorTitle: notice.title, errorBody: notice.body }
        }
      default:
        throw new Error(`no source ${c.source}`)
    }
  }
  const answers: unknown[] = []
  for (const c of scenario.calls) answers.push(await run(c).catch(failureOf))
  return { ...scenario, now: NOW, requests, answers }
}

export const fixtureOf = (feature: Feature) => resolve(import.meta.dir, `../../data/src/${feature}/fixtures/parity/sources.json`)

export const recordAll = async (feature: Feature) => Promise.all(scenarios.filter((s) => s.feature === feature).map(record))

const text = (value: unknown) => `${JSON.stringify(value, null, 1)}\n`

export const FEATURES = ['materials', 'applications', 'files'] as const

if (import.meta.main) {
  if (new Date(NOW).getTimezoneOffset() !== -540) throw new Error(`run with TZ=${ZONE}`)
  const recorded = Object.fromEntries(await Promise.all(FEATURES.map(async (f) => [f, await recordAll(f)] as const)))
  if (process.argv.includes('--print')) console.log(JSON.stringify(recorded))
  else {
    for (const feature of FEATURES) writeFileSync(fixtureOf(feature), text(recorded[feature]))
    Bun.spawnSync(['bunx', 'biome', 'format', '--write', ...FEATURES.map(fixtureOf)])
  }
}
