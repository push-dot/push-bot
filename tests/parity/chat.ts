import { attachmentStage, draftInbox } from '../../data/attachments'
import { createServices } from '../../data/services'
import { createChatSources } from '../../screens/chat/chat-sources'
import { memoryStore } from '../fakes'
import { BASE, errorOf, type Recorded, type Route, routeOf, type Scenario } from './auth'

export const CHAT_NOW = Date.parse('2026-12-03T12:00:00+09:00')

const session = { session: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: CHAT_NOW + 600_000 }) }
const ok = (method: string, path: string, data: unknown, extra: Record<string, unknown> = {}): Route => ({
  method,
  path,
  status: 200,
  body: { data, ...extra },
})
const list = (path: string, data: unknown[]) => ok('GET', path, data, { page: { nextCursor: null, hasMore: false } })
const refused = (method: string, path: string, status: number, code: string): Route => ({
  method,
  path,
  status,
  body: { error: { code, message: code, details: null } },
})
type Call = { source: string; args: unknown[] }
const call = (source: string, ...args: unknown[]) => ({ source, args })

const posting = (id: string, company: string, deadline: string | null = '2026-12-10') => ({
  id,
  company,
  title: '백엔드 엔지니어',
  location: '서울',
  careerMin: 3,
  careerMax: 5,
  deadline,
})
const doc = (id: string, fileName: string) => ({ id, fileName, size: 123_456, createdAt: '2026-12-01T09:00:00+09:00', origin: 'UPLOAD' })
const link = { id: 'l1', title: '깃허브', url: 'https://github.com/seojun', kind: 'github' }
const detail = {
  id: 'b 1',
  kind: 'company',
  displayName: '토스',
  companyName: '토스',
  color: 'violet',
  postingId: 'p1',
  notificationsMuted: false,
  revision: 3,
  createdAt: '2026-12-01T00:00:00Z',
  lastActivityAt: null,
  lastMessage: null,
  unread: false,
  activity: null,
  outcome: null,
  posting: { id: 'p1', title: '프론트엔드 개발자', deadline: '2026-12-20', closed: false },
  fit: null,
  materialCount: 0,
  allowedSites: [],
}
const billing = (spent: number, plan = 'FREE') => ({
  plan,
  monthlyMicroCredits: plan === 'FREE' ? 60_000 : 600_000,
  spentMicroCredits: spent,
  creditsRefillAt: '2026-12-15T00:00:00Z',
  paymentsEnabled: true,
})

type ChatScenario = Scenario & { clipboard?: string }

const STREAM_AT = '2026-12-03T03:00:00Z'
const frame = (body: Record<string, unknown>, seq: number, turn = 'job-1') => ({ type: 'message', data: JSON.stringify({ ...body, seq, at: STREAM_AT, turn }) })
const text = (t: string, seq: number) => frame({ type: 'token', text: t }, seq)
const ended = (status: number, body?: unknown) => ({
  type: 'error',
  kind: 'Response',
  status,
  message: '',
  data: body === undefined ? undefined : JSON.stringify(body),
})
const cut = { type: 'error', kind: 'Network', message: 'the event stream ended' }
const transcript = (data: unknown[] = []) => ok('GET', '/bots/b1/transcript?limit=30', data, { page: { nextCursor: null, hasMore: false }, live: null })
const renewed = ok('POST', '/auth/refresh', { accessToken: 'new', refreshToken: 'r2', expiresIn: 900 })

export const chatScenarios: ChatScenario[] = [
  {
    name: 'chat-reads',
    secrets: session,
    routes: [
      ok('GET', '/bots/b%201', detail),
      ok('GET', '/me/consents', { referenceData: false, updatedAt: null, terms: null }),
      ok('GET', '/bots/b%201/transcript/matches?q=%EC%84%9C%EB%A5%98', {
        total: 2,
        items: [
          { messageId: 'm1', turnId: 't1', at: '2026-12-02T10:00:00Z' },
          { messageId: 'm2', turnId: 't2', at: '2026-12-02T11:00:00Z' },
        ],
      }),
      ok('GET', '/billing', billing(60_000)),
      ok('POST', '/documents/f1/profile', { documentId: 'd9', jobId: 'j1' }),
      refused('POST', '/documents/f2/profile', 500, 'X'),
    ],
    calls: [
      call('chatBot', 'b 1'),
      call('chatConsent', 'b 1', 0),
      call('chatMatches', 'b 1', '서류'),
      call('chatCredits', 'b 1', true, true),
      call('chatCredits', 'b 1', false, true),
      call('chatConvert', 'f1'),
      call('chatConvert', 'f2'),
      call('chatChips', 'push'),
      call('chatChips', 'company'),
      call('chatPostingLink', 'p 1'),
      call('chatCopiedLink', 'b 1'),
    ],
  },
  {
    name: 'chat-quick-sheets',
    secrets: session,
    routes: [
      list('/me/bookmarks?limit=50', [posting('p1', '토스'), posting('p2', '당근', null)]),
      refused('GET', '/me/posting-views?limit=50', 503, 'DOWN'),
      list('/sources?kind=UPLOAD&limit=100', [doc('d1', '이력서.pdf')]),
      list('/applications?limit=50', [
        { id: 'a1', jobId: 'j1', company: '토스', title: '백엔드', stage: 'INTERVIEW', appliedAt: '2026-11-20T00:00:00Z', createdAt: '2026-11-19T00:00:00Z' },
      ]),
      refused('GET', '/me/offers?box=received&limit=50', 503, 'DOWN'),
    ],
    calls: [
      call('chatQuick', 'b1', 'fit'),
      call('chatQuick', 'b1', 'boost'),
      call('chatQuick', 'b1', 'status'),
      call('chatQuick', 'b1', 'reply'),
      call('chatQuick', 'b1', 'deadline'),
    ],
  },
  {
    name: 'chat-mentions',
    secrets: session,
    routes: [
      list('/me/bookmarks?limit=20', [posting('p1', '토스')]),
      refused('GET', '/sources?kind=UPLOAD&limit=100', 503, 'DOWN'),
      list('/me/links?limit=100', [link]),
    ],
    calls: [call('@mentions', '안녕'), call('@mentions', '안녕 @'), call('@mentions', '안녕 @토'), call('@mentions', '안녕 @없는')],
  },
  {
    name: 'chat-staging-and-drafts',
    secrets: session,
    routes: [],
    calls: [
      call('chatAttach', 'b1', 'app:/tmp/picked/1.pdf', '이력서.pdf', 'application/pdf', 3),
      call('chatAttach', 'b1', 'app:/tmp/picked/2.exe', 'a.exe', '', 3),
      call('chatMention', 'b1', 'posting', 'p1', '토스 백엔드', '이거 봐줘 @토'),
      call('chatMention', 'b1', 'file', 'd1', '이력서', '@'),
      call('chatStaged', 'b1', 0),
      call('chatUnstage', 'b1', 'posting-p1'),
      call('chatStaged', 'b1', 1),
      call('chatDraftAdd', 'b1', '첫째 자료'),
      call('chatDraftAdd', 'b1', '둘째 자료'),
      call('chatDraftTake', 'b1', '안녕'),
      call('chatDraftTake', 'b1', '그대로'),
      call('chatOpenReview', 'b1', [
        { sign: '', text: '# 김서준' },
        { sign: '+', text: '## 경력' },
        { sign: '-', text: '토스 | 백엔드 | 2021.03 – 현재' },
        { sign: '+', text: '결제 시스템 처리량을 30% 높였어요' },
      ]),
      call('chatReview', 'b1'),
      call('chatReview', 'b2'),
    ],
  },
  {
    name: 'chat-pick-and-change',
    secrets: session,
    routes: [
      list('/sources?kind=UPLOAD&limit=100', [doc('d1', '이력서.pdf'), doc('d2', '포트폴리오.pdf')]),
      refused('GET', '/me/bookmarks?limit=50', 503, 'DOWN'),
    ],
    calls: [
      call('chatPickList', 'b1'),
      call('chatChangeOpen', 'b1', '이력서'),
      call('chatChange', 'b1', 'menu'),
      call('chatChange', 'b1', 'docs'),
      call('chatChange', 'b1', 'bookmarks'),
    ],
  },
  {
    name: 'chat-clipboard',
    secrets: session,
    clipboard: '  https://toss.im/jobs/1  ',
    routes: [],
    calls: [
      call('chatCopiedLink', 'b1'),
      call('chatReadClipboard', 'b1', 'link'),
      call('chatCopiedLink', 'b1'),
      call('chatReadClipboard', 'b1', 'gap'),
      call('chatCopiedLink', 'b1'),
    ],
  },
  {
    name: 'chat-mentions-cache',
    secrets: session,
    routes: [
      list('/me/bookmarks?limit=20', [posting('p1', '토스')]),
      list('/sources?kind=UPLOAD&limit=100', [doc('d1', '이력서.pdf')]),
      list('/me/links?limit=100', [link]),
    ],
    calls: [
      call('@together', call('chatMentionLists', 'b1'), call('chatMentionLists', 'b1'), call('chatMentionLists', 'b1')),
      call('@advance', 30_000),
      call('@mentions', '@토'),
      call('@advance', 1),
      call('@mentions', '@'),
    ],
  },
  {
    name: 'chat-account-switch',
    secrets: session,
    routes: [
      ok('GET', '/me/consents', { referenceData: true, updatedAt: null, terms: null }),
      list('/me/bookmarks?limit=20', [posting('p1', '토스')]),
      list('/sources?kind=UPLOAD&limit=100', []),
      list('/me/links?limit=100', []),
    ],
    calls: [
      call('chatConsent', 'b1', 0),
      call('chatDraftAdd', 'b1', '첫째 자료'),
      call('chatOpenReview', 'b1', [{ sign: '+', text: '## 경력' }]),
      call('@mentions', '@'),
      call('@clearSession'),
      call('chatDraftTake', 'b1', ''),
      call('chatReview', 'b1'),
      call('@mentions', '@'),
    ],
  },
  {
    name: 'chat-stream-send',
    secrets: session,
    routes: [transcript()],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '검토해 줘'),
      call('chatThread', 'b1', 1),
      call('@push', text('좋아요, ', 1)),
      call('@push', text('볼게요', 2)),
      call('@push', cut),
      call('chatThread', 'b1', 2),
      call('@push', frame({ type: 'done', operation: null }, 3)),
    ],
  },
  {
    name: 'chat-stream-resend',
    secrets: session,
    routes: [transcript(), renewed],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '공고 봐 줘'),
      call('chatThread', 'b1', 1),
      call('@push', ended(401)),
      call('chatThread', 'b1', 2),
      call('@push', text('읽었어요', 1)),
    ],
  },
  {
    name: 'chat-stream-reattach',
    secrets: session,
    routes: [transcript(), renewed],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '계속'),
      call('chatThread', 'b1', 1),
      call('@push', frame({ type: 'token', text: '하는 중' }, 4, 't2')),
      call('@push', ended(401)),
      call('chatThread', 'b1', 2),
      call('@push', ended(204)),
      call('chatThread', 'b1', 3),
    ],
  },
  {
    name: 'chat-stream-consent',
    secrets: session,
    routes: [transcript(), ok('PUT', '/me/consents', { referenceData: true }), ok('PATCH', '/me/settings', {})],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '서류 봐 줘'),
      call('chatThread', 'b1', 1),
      call('@push', ended(403, { error: { code: 'CONSENT_REQUIRED', message: '막혔어요', details: {} } })),
      call('chatGrant', 'b1'),
      call('chatThread', 'b1', 2),
      call('@push', text('봤어요', 1)),
    ],
  },
  {
    name: 'chat-stream-account-switch',
    secrets: session,
    routes: [transcript()],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '이전 계정'),
      call('chatThread', 'b1', 1),
      call('@clearSession'),
      call('@signIn'),
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '다음 계정'),
      call('chatThread', 'b1', 1),
      call('@deliver', 0, text('이전 계정의 답', 1)),
      call('chatFlush', 'b1'),
      call('@push', text('다음 계정의 답', 1)),
    ],
  },
  {
    name: 'chat-stream-stop',
    secrets: session,
    routes: [transcript(), ok('POST', '/bots/b1/stream/cancel', { status: 'CANCELLED', resumable: false })],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatSend', 'b1', '해 줘'),
      call('chatThread', 'b1', 1),
      call('@push', text('하는 중', 1)),
      call('chatStop', 'b1'),
      call('@push', text('늦은 토큰', 2)),
    ],
  },
  {
    name: 'chat-attach-refused',
    secrets: session,
    routes: [transcript(), refused('POST', '/sources?kind=RESUME', 413, 'PAYLOAD_TOO_LARGE')],
    calls: [
      call('chatThread', 'b1', 0),
      call('chatAttach', 'b1', 'app:/tmp/picked/1.pdf', '이력서.pdf', 'application/pdf', 3),
      call('chatSend', 'b1', '봐 줘'),
      call('chatThread', 'b1', 1),
    ],
  },
  {
    name: 'chat-profile-changes',
    secrets: session,
    routes: [
      ok('GET', '/me/profile/changes/c1', { id: 'c1', fields: ['headline'], undone: false, createdAt: '2026-12-01T00:00:00Z' }),
      ok('GET', '/me/profile/changes/c2', { id: 'c2', fields: ['skills'], undone: true, createdAt: '2026-12-01T00:00:00Z' }),
      refused('GET', '/me/profile/changes/c3', 404, 'NOT_FOUND'),
      refused('GET', '/me/profile/changes/c4', 503, 'DOWN'),
      ok('POST', '/me/profile/changes/c1/undo', {}),
      refused('POST', '/me/profile/changes/c2/undo', 409, 'CONFLICT'),
      refused('POST', '/me/profile/changes/c4/undo', 503, 'DOWN'),
    ],
    calls: [
      call('profileChanges', ['c1', 'c2', 'c3', 'c4']),
      call('undoProfileChange', 'c1'),
      call('undoProfileChange', 'c2'),
      call('undoProfileChange', 'c4'),
    ],
  },
]

type Event = Record<string, unknown>
type Logged = { method: string; path: string; authorization: string | null; body: unknown }

const PENDING = { pending: true }
const NEXT_SESSION = { accessToken: 'next', refreshToken: 'r2', accessExpiresAt: CHAT_NOW + 600_000 }

export const recordChat = async (scenario: ChatScenario): Promise<Recorded> => {
  attachmentStage.clear()
  draftInbox.clear()
  const store = memoryStore(scenario.secrets)
  const log: Logged[] = []
  const route = routeOf(scenario.routes)
  const fetch = async (url: string, init: RequestInit) => {
    const headers = (init.headers ?? {}) as Record<string, string>
    log.push({
      method: init.method ?? 'GET',
      path: url.replace(BASE, ''),
      authorization: headers.Authorization ?? null,
      body: typeof init.body === 'string' ? JSON.parse(init.body) : null,
    })
    return route({ url, method: init.method ?? 'GET', headers })
  }
  let clock = CHAT_NOW
  let keys = 0
  const services = createServices({ store, baseUrl: BASE, fetch, now: () => clock, uuid: () => `key-${++keys}` })
  const streams: ((event: Event) => unknown)[] = []
  let opened = () => {}
  const sources = createChatSources({
    servicesOf: () => services,
    now: () => clock,
    readClipboard: async () => scenario.clipboard ?? '',
    upload: async () => (await services.api.post<{ id: string }>('sources', { query: { kind: 'RESUME' } })).id,
    streamFetch: (url, init) => {
      const headers = (init.headers ?? {}) as Record<string, string>
      log.push({
        method: init.method ?? 'GET',
        path: url.replace(BASE, ''),
        authorization: headers.Authorization ?? null,
        body: typeof init.body === 'string' ? JSON.parse(init.body) : null,
      })
      streams.push(init.exactStream as unknown as (event: Event) => unknown)
      opened()
      return new Promise(() => {})
    },
  }) as unknown as Record<string, (args: unknown[], store: unknown, storage?: unknown) => Promise<unknown>>
  const answers: unknown[] = []
  for (const c of scenario.calls) {
    if (c.source === '@clearSession') services.sessions.clear()
    else if (c.source === '@signIn') services.sessions.save(NEXT_SESSION)
    else if (c.source === '@deliver') streams[Number(c.args[0])]?.(c.args[1] as Event)
    else if (c.source === '@advance') clock += Number(c.args[0])
    else if (c.source === '@mentions') {
      const at = (await sources.chatMentionAt?.([c.args[0]], store)) as { open: boolean; query: string }
      if (!at.open) answers.push({ open: false, empty: '', groups: [], firstId: '' })
      else answers.push(await sources.chatMentions?.([at.query, await sources.chatMentionLists?.(['b1'], store)], store))
    } else if (c.source === '@together') {
      const asked = (c.args as Call[]).map((t) => Promise.resolve(sources[t.source]?.(t.args, store)).catch(errorOf))
      answers.push(...(await Promise.all(asked)))
    } else if (c.source === '@push') answers.push(streams.at(-1)?.(c.args[0] as Event))
    else {
      const asked = Promise.resolve(sources[c.source]?.(c.args, store, { fs: {} })).catch(errorOf)
      const streamed = new Promise((done) => {
        opened = () => done(PENDING)
      })
      answers.push(await Promise.race([asked, streamed]))
    }
  }
  return { ...scenario, requests: log, answers, secretsAfter: Object.fromEntries([...store.values.entries()].sort()) }
}

export const recordChats = async () => {
  const recorded: Recorded[] = []
  for (const scenario of chatScenarios) recorded.push(await recordChat(scenario))
  return recorded
}
