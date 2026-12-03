import type { BotRef, Material, MaterialDetail, MaterialKind, MaterialSection, MaterialsPage } from '../data/api/contract/bot-contract'
import type { LinkKind } from '../data/api/contract/types'

export type MaterialTab = 'all' | MaterialSection
export type AddAction = 'link' | 'upload' | 'browse'

export type MaterialRow = {
  key: string
  type: 'section' | 'material'
  section: MaterialSection
  count: number
  kind: MaterialKind
  id: string
  title: string
  sub: string
  askTitle: string
  done: string
}

export type MaterialsListState = 'list' | 'empty'

export type MaterialsView = {
  state: MaterialsListState
  title: string
  body: string
  action: AddAction
  actionLabel: string
  // The query this answer is for, so a screen can tell a stale list from the one it asked for.
  tab: string
  q: string
  // Where the empty bookmark tab's 공고 둘러보기 opens; filled by the data layer.
  appUrl: string
  webUrl: string
  hasMore: boolean
  rows: MaterialRow[]
}

export type Fact = { label: string; value: string }

export type MaterialDetailView = {
  found: boolean
  kind: MaterialKind
  id: string
  title: string
  /** The name a shared copy takes: an uploaded file keeps its own name and extension, which the title drops. */
  shareName: string
  openLabel: string
  openUrl: string
  openAppUrl: string
  facts: Fact[]
}

export type BotChoice = { id: string; name: string; kind: string; color: string; body: string; foldDark: string; foldLight: string }

export const MATERIALS_TITLE = '자료'
export const SEARCH_PLACEHOLDER = '자료 이름, 회사, 주소로 검색'
export const SEND_LABEL = '보내기'
export const CANCEL_LABEL = '취소'
export const DELETE_CONFIRM = '삭제'
export const UNDO_LABEL = '되돌리기'
export const CITED = '경력 기록에서 쓰고 있어 지울 수 없어요'
export const RESTORE_FAILED = '되돌리지 못했어요'
export const SEND_PICK_HINT = '어느 Bot한테 보낼까요?'
export const CREATE_PICK_HINT = '어느 Bot에서 만들까요?'
export const LINK_ADD = { title: '링크 추가', submit: '추가하기' }
export const LINK_URL_LABEL = '링크 주소'
export const LINK_URL_PLACEHOLDER = 'https://'

export const TABS: { key: MaterialTab; label: string }[] = [
  { key: 'all', label: '전체' },
  { key: 'doc', label: '서류' },
  { key: 'bookmark', label: '북마크' },
  { key: 'link', label: '링크' },
]

export const SECTION_LABEL: Record<MaterialSection, string> = { doc: '서류', bookmark: '북마크', link: '링크' }
export const ADD_LABEL: Record<AddAction, string> = { link: '링크 추가', upload: '서류 올리기', browse: '공고 둘러보기' }

const EMPTY: Record<MaterialTab, { title: string; body: string; action: AddAction }> = {
  all: {
    title: '아직 자료가 없어요',
    body: '서류를 올리거나 공고를 북마크하고, 링크를 추가하면\n여기 모여요. Bot이 만든 서류도 자동으로 들어와요.',
    action: 'upload',
  },
  doc: { title: '아직 서류가 없어요', body: '이력서나 경력기술서를 올리면 모든 Bot이\n함께 써요. Bot이 고친 서류도 여기에 저장돼요.', action: 'upload' },
  bookmark: { title: '북마크한 공고가 없어요', body: '채용공고에서 북마크하면 여기 모여요.\nBot한테 공고를 바로 보낼 수 있어요.', action: 'browse' },
  link: { title: '저장한 링크가 없어요', body: 'GitHub, 블로그, 포트폴리오 주소를 저장해\n두면 Bot이 서류를 고칠 때 참고해요.', action: 'link' },
}

const SEARCH_EMPTY_BODY = '자료 이름, 회사 이름, 링크 주소로\n찾아요. 다른 단어로 다시 검색해 보세요.'

// A file and a Push document open in the doc viewer (fo-mobile OPEN_LABEL); a posting and a link open outside the app.
const OPEN_LABEL: Record<MaterialKind, string> = { file: '서류로 들어가기', document: '서류로 들어가기', posting: '공고로 이동', link: '바로가기' }
const OPENS_OUTSIDE: readonly MaterialKind[] = ['posting', 'link']
const NOUN: Record<MaterialKind, string> = { file: '서류', document: '서류', posting: '북마크', link: '링크' }
const SECTION_OF: Record<MaterialKind, MaterialSection> = { file: 'doc', document: 'doc', posting: 'bookmark', link: 'link' }

const LINK_LABEL: Record<LinkKind | 'linkedin', string> = {
  job: '채용 페이지',
  github: 'GitHub',
  portfolio: '포트폴리오',
  blog: '블로그',
  linkedin: 'LinkedIn',
  other: '기타',
}

const EMPLOYMENT_LABEL: Record<string, string> = { full_time: '정규직', contract: '계약직', intern: '인턴', freelance: '프리랜서', dispatch: '파견' }

const FACT = {
  kind: '종류',
  madeAt: '만든 곳',
  edited: '수정',
  usedIn: '쓰인 대화',
  deadline: '마감',
  career: '경력',
  location: '위치',
  bookmark: '북마크',
  address: '주소',
  added: '추가',
}

const SOON_DAYS = 7
const DAY_MS = 24 * 60 * 60_000
const HANGUL = { base: 0xac00, last: 11171, finals: 28 }
const PROFILE_HOSTS = new Set(['github.com'])
const LINKEDIN_HOST = /(^|\.)linkedin\.com$/
const FILE_EXTENSION = /(?<=.)\.(pdf|docx?|hwpx?|pptx?|xlsx?|txt|md|png|jpe?g)$/i
const WEB_URL = /^https?:\/\/[^\s@/]+\.[^\s@]+$/i
const GITHUB_OWNER_REPO = /^[\w-]+\/[\w.-]+$/
const JOINER = ' · '

export const hasBatchim = (word: string) => {
  const code = word.charCodeAt(word.length - 1) - HANGUL.base
  return code >= 0 && code <= HANGUL.last && code % HANGUL.finals !== 0
}

export const monthDay = (d: Date) => `${d.getMonth() + 1}월 ${d.getDate()}일`

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
const daysBetween = (from: Date, to: Date) => Math.round((startOfDay(to) - startOfDay(from)) / DAY_MS)

const timeOf = (d: Date) => {
  const h = d.getHours()
  return `${h < 12 ? '오전' : '오후'} ${h % 12 || 12}:${String(d.getMinutes()).padStart(2, '0')}`
}

const fileSize = (bytes: number) => (bytes >= 1_000_000 ? `${(bytes / 1_000_000).toFixed(1)}MB` : `${Math.max(1, Math.round(bytes / 1000))}KB`)

const dateOf = (iso: string): Date | null => {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? null : d
}

// A date-only value is a local day, not UTC midnight.
const dayOf = (value: string | null): Date | null => {
  if (value === null) return null
  const day = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value)
  return day ? new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3])) : dateOf(value)
}

const deadlineLabel = (deadline: Date | null, now: Date) => {
  if (deadline === null) return '상시 채용'
  const left = daysBetween(now, deadline)
  return left >= 0 && left <= SOON_DAYS ? `마감 ${monthDay(deadline)}(D-${left})` : `마감 ${monthDay(deadline)}`
}

const botName = (bot: BotRef) => (bot.kind === 'push' ? bot.displayName : `${bot.displayName} Bot`)

const madeByLabel = (m: Extract<Material, { kind: 'file' | 'document' }>) => {
  if (m.origin === 'UPLOAD') return '직접 올림'
  if (!m.createdBy) return 'Bot이 만듦'
  return m.createdBy.kind === 'push' ? `${m.createdBy.displayName}이 만듦` : `${m.createdBy.displayName} Bot이 만듦`
}

const noScheme = (url: string) => url.trim().replace(/^[a-z][a-z0-9+.-]*:\/\//i, '')
const first = (text: string, separators: RegExp) => text.split(separators)[0] ?? ''

const bareHost = (url: string) => first(noScheme(url).replace(/^[^/?#@]*@/, ''), /[/?#:]/).replace(/^www\./i, '')

export const hostOf = (url: string) => {
  const host = bareHost(url)
  if (!PROFILE_HOSTS.has(host.toLowerCase())) return host
  const owner = first(noScheme(url).replace(/^[^/?#]*/, ''), /[?#]/)
    .split('/')
    .find((part) => part !== '')
  return owner === undefined ? host : `${host}/${owner}`
}

const linkKindOf = (m: Extract<Material, { kind: 'link' }>): LinkKind | 'linkedin' => (LINKEDIN_HOST.test(m.host) ? 'linkedin' : m.linkKind)

export const materialTitle = (m: Material): string =>
  m.kind === 'posting'
    ? `${m.company}${JOINER}${m.title}`
    : m.kind === 'link'
      ? hostOf(m.url)
      : m.kind === 'file'
        ? m.title.replace(FILE_EXTENSION, '')
        : m.title

const monthDayOf = (iso: string) => {
  const d = dateOf(iso)
  return d === null ? null : monthDay(d)
}

// An unreadable date shows nothing rather than "NaN월".
const dayText = (iso: string) => monthDayOf(iso) ?? ''

const subOf = (m: Material, now: Date): string => {
  switch (m.kind) {
    case 'file':
      return `${dayText(m.updatedAt)}${JOINER}${madeByLabel(m)}`
    case 'document':
      return `Push 프로필${JOINER}${dayText(m.updatedAt)}`
    case 'posting':
      return `공고${JOINER}${deadlineLabel(dayOf(m.deadline), now)}${JOINER}북마크 ${dayText(m.bookmarkedAt)}`
    case 'link':
      return `링크${JOINER}${LINK_LABEL[linkKindOf(m)]}${JOINER}${dayText(m.addedAt)} 추가`
  }
}

export const searchEmptyTitle = (q: string) => {
  const word = q.trim()
  return `‘${word}’${hasBatchim(word) ? '과' : '와'} 맞는 자료가 없어요`
}

export const mergePages = (pages: MaterialsPage[]): MaterialsPage | null => {
  const [first] = pages
  if (!first) return null
  const last = pages[pages.length - 1] ?? first
  return {
    counts: first.counts,
    sections: first.sections.map((s, i) => ({
      section: s.section,
      items: pages.flatMap((p) => p.sections[i]?.items ?? []),
      nextCursor: last.sections[i]?.nextCursor ?? null,
    })),
  }
}

export const materialsView = (page: MaterialsPage, tab: MaterialTab, q: string, now: Date): MaterialsView => {
  const base = { title: '', body: '', action: 'link' as AddAction, actionLabel: '', tab, q, appUrl: '', webUrl: '', hasMore: false, rows: [] }
  const rows = page.sections.flatMap((s): MaterialRow[] => {
    if (s.items.length === 0) return []
    const head: MaterialRow = {
      key: s.section,
      type: 'section',
      section: s.section,
      count: page.counts[s.section],
      kind: 'file',
      id: '',
      title: SECTION_LABEL[s.section],
      sub: '',
      askTitle: '',
      done: '',
    }
    const items = s.items.map((m): MaterialRow => {
      const copy = deleteCopy(m.kind, detailTitle(m))
      return {
        key: `${m.kind}:${m.id}`,
        type: 'material',
        section: SECTION_OF[m.kind],
        count: 0,
        kind: m.kind,
        id: m.id,
        title: materialTitle(m),
        sub: subOf(m, now),
        askTitle: copy.title,
        done: copy.done,
      }
    })
    return [head, ...items]
  })
  if (rows.length > 0) return { ...base, state: 'list', hasMore: tab !== 'all' && page.sections.some((s) => s.nextCursor !== null), rows }
  if (q.trim()) return { ...base, state: 'empty', title: searchEmptyTitle(q), body: SEARCH_EMPTY_BODY, actionLabel: '' }
  const empty = EMPTY[tab]
  return {
    ...base,
    state: 'empty',
    title: empty.title,
    body: empty.body,
    action: empty.action,
    actionLabel: ADD_LABEL[empty.action],
  }
}

const careerOf = (min: number | null, max: number | null): string | null => {
  if (min === null && max === null) return null
  if (!min && !max) return '신입'
  return max ? `${min ?? 0}–${max}년` : `${min}년 이상`
}

const factsOf = (rows: [string, string | null | undefined][]): Fact[] => rows.flatMap(([label, value]) => (value ? [{ label, value }] : []))

const edited = (iso: string) => {
  const d = dateOf(iso)
  return d === null ? null : `${monthDay(d)} ${timeOf(d)}`
}

const deadlineFact = (m: Extract<Material, { kind: 'posting' }>, now: Date) => {
  const deadline = dayOf(m.deadline)
  if (deadline === null) return '상시 채용'
  const left = daysBetween(now, deadline)
  return m.closed || left < 0 ? `${monthDay(deadline)} (마감)` : `${monthDay(deadline)} (D-${left})`
}

const usedByText = (usedBy: BotRef[]) => usedBy.map(botName).join(', ')

const madeByFact = (m: Extract<Material, { kind: 'file' | 'document' }>) => (m.origin === 'UPLOAD' ? '직접 올림' : m.createdBy && botName(m.createdBy))

export const detailFacts = (d: MaterialDetail, now: Date): Fact[] => {
  switch (d.kind) {
    case 'file':
      return factsOf([
        [FACT.kind, [d.pageCount === null ? null : `${d.pageCount}쪽`, fileSize(d.size)].filter(Boolean).join(JOINER)],
        [FACT.madeAt, madeByFact(d)],
        [FACT.edited, edited(d.updatedAt)],
        [FACT.usedIn, usedByText(d.usedBy)],
      ])
    case 'document':
      return factsOf([
        [FACT.kind, 'Push 프로필'],
        [FACT.madeAt, madeByFact(d)],
        [FACT.edited, edited(d.updatedAt)],
        [FACT.usedIn, usedByText(d.usedBy)],
      ])
    case 'posting':
      return factsOf([
        [FACT.deadline, deadlineFact(d, now)],
        [FACT.career, [careerOf(d.careerMin, d.careerMax), d.employmentType ? EMPLOYMENT_LABEL[d.employmentType] : null].filter(Boolean).join(JOINER)],
        [FACT.location, d.location],
        [FACT.bookmark, monthDayOf(d.bookmarkedAt)],
      ])
    case 'link':
      return factsOf([
        [FACT.address, hostOf(d.url)],
        [FACT.kind, LINK_LABEL[linkKindOf(d)]],
        [FACT.added, monthDayOf(d.addedAt)],
      ])
  }
}

export const detailTitle = (m: Material) => (m.kind === 'link' ? m.title : materialTitle(m))

export const detailView = (d: MaterialDetail | null, kind: MaterialKind, id: string, now: Date, openUrl = '', openAppUrl = ''): MaterialDetailView =>
  d === null
    ? { found: false, kind, id, title: '', shareName: '', openLabel: '', openUrl: '', openAppUrl: '', facts: [] }
    : {
        found: true,
        kind: d.kind,
        id: d.id,
        title: detailTitle(d),
        shareName: d.kind === 'file' ? d.title : detailTitle(d),
        openLabel: OPEN_LABEL[d.kind],
        openUrl: OPENS_OUTSIDE.includes(d.kind) ? openUrl : '',
        openAppUrl: OPENS_OUTSIDE.includes(d.kind) ? openAppUrl : '',
        facts: detailFacts(d, now),
      }

export const deleteCopy = (kind: MaterialKind, title: string) => {
  const noun = NOUN[kind]
  return {
    title: `‘${title}’${hasBatchim(title) ? '을' : '를'} 삭제할까요?`,
    body: '30일 뒤 완전히 지워져요.',
    done: `${noun}를 삭제했어요`,
    failed: `${noun}를 삭제하지 못했어요`,
  }
}

export const isWebUrl = (url: string) => WEB_URL.test(url)

export const linkKindFromUrl = (url: string): LinkKind =>
  /github\.com/.test(url)
    ? 'github'
    : /velog|tistory|medium|brunch|blog/.test(url)
      ? 'blog'
      : /notion|portfolio|behance/.test(url)
        ? 'portfolio'
        : /career|jobs|recruit|wanted|saramin|jobkorea|greeting/.test(url)
          ? 'job'
          : 'other'

export const fullLinkUrl = (typed: string, picked: LinkKind | null) => {
  const url = typed.trim()
  if (picked === 'github' && GITHUB_OWNER_REPO.test(url)) return `https://github.com/${url}`
  // A scheme typed in capitals (a phone's keyboard capitalises the first letter) is the same scheme; send it lower case.
  return /^https?:\/\//i.test(url) ? url.replace(/^https?/i, (scheme) => scheme.toLowerCase()) : `https://${url}`
}

export type LinkDraft = { full: string; kind: string; valid: boolean }

// What the link sheet shows for the typed address: the address to send, the chip that is on (picked, else guessed), and whether Save is allowed.
export const linkDraft = (typed: string, picked: string): LinkDraft => {
  const pickedKind = picked === '' ? null : (picked as LinkKind)
  const full = fullLinkUrl(typed, pickedKind)
  return { full, kind: pickedKind ?? (typed.trim() ? linkKindFromUrl(typed) : ''), valid: isWebUrl(full) }
}
