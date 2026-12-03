import { hasBatchim } from './materials'

// The doc viewer, its rename sheet and the 지원용 프로필 sheet. Words and rules are fo-mobile features/my.

export const DOC_VIEWER_COPY = {
  title: '서류 보기',
  share: '공유',
  more: '더 보기',
  empty: '미리보기는 곧 볼 수 있어요',
  sendToBot: 'Bot한테 보내기',
  toProfile: '지원용 프로필로 전환',
  present: '현재',
  previewSuffix: ' 서류 미리보기',
  loadFailed: '서류를 불러오지 못했어요',
} as const

export const DOC_RENAME_COPY = {
  title: '서류 이름 바꾸기',
  description: '서류 목록과 지원할 때 이 이름으로 보여요.',
  field: '서류 이름',
  placeholder: '서류 이름을 입력하세요',
  clear: '모두 지우기',
  save: '적용',
  failed: '서류 이름을 바꾸지 못했어요',
} as const

export const DOC_TO_PROFILE_COPY = {
  action: '만들기',
  title: '지원용 프로필로 만들까요?',
  body: '이 이력서로 지원용 프로필을 새로 만들어요. 내 프로필(기본)은 바뀌지 않아요.',
  failed: '지원용 프로필을 만들지 못했어요',
} as const

export const DOC_COPY_COPY = { done: '서류를 복제했어요', failed: '서류를 복제하지 못했어요' } as const
export const DOC_MENU_COPY = { rename: '이름 변경', renameDocument: '이름 바꾸기', duplicate: '복제하기', remove: '서류 삭제하기' } as const
export const PREVIEW_HEADINGS = ['경력', '프로젝트', '기술 스택'] as const

export const DOC_TITLE_MAX = 40
export const COPY_TITLE_MAX = 300
export const COPY_SUFFIX = ' 사본'
const COPY_DEFAULT_TEMPLATE = 'SIMPLE'
const COPY_DEFAULT_LANGUAGE = 'ko'

// fo-mobile shared/utils FILE_EXTENSION: the ending a person does not see in a name.
const FILE_EXTENSION = /(?<=.)\.(pdf|docx?|hwpx?|pptx?|xlsx?|txt|md|png|jpe?g)$/i
export const displayName = (name: string) => name.replace(FILE_EXTENSION, '')
export const extensionOf = (name: string) => name.slice(displayName(name).length)
// A name that already ends in the file's own extension keeps it once: `x.pdf` for a pdf is `x.pdf`, not `x.pdf.pdf`.
export const renamedFileName = (next: string, fileName: string) => {
  const extension = extensionOf(fileName)
  return extension !== '' && next.toLowerCase().endsWith(extension.toLowerCase()) ? next : `${next}${extension}`
}

// A title counts what a person sees: one code point each.
const clipTitle = (title: string, max = DOC_TITLE_MAX) => Array.from(title).slice(0, max).join('')

export const copyTitle = (title: string) => `${clipTitle(title, COPY_TITLE_MAX - Array.from(COPY_SUFFIX).length)}${COPY_SUFFIX}`

export type CopySource = { applicationId: string | null; title: string; kind: string; template?: string; language?: string }
export type CopyVersion = { content: unknown; blocks?: { id: string; text: string; evidenceRefs?: unknown }[] }

export const copyBody = (doc: CopySource) => ({
  applicationId: doc.applicationId,
  title: copyTitle(doc.title),
  kind: doc.kind,
  template: doc.template || COPY_DEFAULT_TEMPLATE,
  language: doc.language || COPY_DEFAULT_LANGUAGE,
})

export const copyVersionBody = (revision: number, version: CopyVersion) => ({
  expectedRevision: revision,
  content: version.content,
  blocks: (version.blocks ?? []).map(({ id, text, evidenceRefs }) => ({ id, text, ...(evidenceRefs === undefined ? {} : { evidenceRefs }) })),
})

export const deleteDocBody = (fileName: string) => {
  const name = displayName(fileName)
  return `${name}${hasBatchim(name) ? '을' : '를'} 서류에서 지워요. 이 서류로 지원한 기록은 남아요.`
}

// ---- the paper preview (fo-mobile ResumePaper) ----

export type PreviewCareer = { company: string; role: string; period: string; bullets: string }
export type PreviewView = {
  has: boolean
  label: string
  name: string
  contact: string
  intro: string
  careers: PreviewCareer[]
  projects: string[]
  skills: string
}

export const emptyPreview: PreviewView = { has: false, label: '', name: '', contact: '', intro: '', careers: [], projects: [], skills: '' }

/** push-be `GET sources/:id/profile-draft`. */
export type ProfileDraftWire = {
  displayName: string
  headline: string
  tenureYears: number | null
  intro: string
  careers: { company: string; title: string; start: string; end: string }[]
  skills: string[]
}

const ymDot = (ym: string) => ym.replace('-', '.')
export const previewPeriod = (startedOn: string, endedOn: string | null | undefined) =>
  `${ymDot(startedOn)} – ${endedOn ? ymDot(endedOn) : DOC_VIEWER_COPY.present}`
export const previewBullets = (description: string) =>
  description
    .split('\n')
    .filter(Boolean)
    .map((line) => `· ${line}`)
    .join('\n')
export const previewContact = (email: string | null, links: string[]) => [email, ...links].filter(Boolean).join(' · ')

// fo-mobile toResumeDraft: the draft has no projects or career text, so the paper shows its placeholder bars for them.
// The contact line is the profile's contact and saved profile links, as fo-mobile ResumePaper's e-mail and links.
export const previewOf = (d: ProfileDraftWire, contact = ''): PreviewView => ({
  has: true,
  label: `${d.displayName}${DOC_VIEWER_COPY.previewSuffix}`,
  name: d.displayName,
  contact,
  intro: d.intro,
  careers: d.careers.map((c) => ({ company: c.company, role: c.title, period: previewPeriod(c.start, c.end || null), bullets: '' })),
  projects: [],
  skills: d.skills.join(' · '),
})

// ---- a Push document's body (fo-mobile hubProfile, push-doc-screen) ----

export const PUSH_DOC_COPY = {
  hubBadge: '지원용 프로필',
  making: '만드는 중',
  intro: '소개',
  career: '경력',
  skills: '기술 스택',
  empty: '아직 보여 줄 내용이 없어요',
} as const

const SECTION_ALIASES = {
  intro: ['소개', 'intro'],
  careers: ['경력', 'careers', 'career'],
  skills: ['기술', '기술 스택', 'skills', 'skill'],
  headline: ['한 줄', '헤드라인', 'headline'],
} as const
type Section = keyof typeof SECTION_ALIASES | 'skip'
const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/
const STOPPED_JOB = ['FAILED', 'DEAD', 'CANCELLED']
const SETTLED_JOB = ['DONE', ...STOPPED_JOB]
export const jobSettled = (status: string) => SETTLED_JOB.includes(status)
// A job that ended without a profile: the document stays empty and says so, as against one that is still being made.
export const jobStopped = (status: string) => STOPPED_JOB.includes(status)

export type ProfileCareer = { company: string; role: string; period: string; description: string; ended: boolean }
export type DocBody = { headline: string; intro: string; careers: ProfileCareer[]; skills: string[] }
export const emptyBody: DocBody = { headline: '', intro: '', careers: [], skills: [] }

type Node = { type?: unknown; text?: unknown; content?: unknown }
const nodeText = (n: Node): string =>
  (typeof n.text === 'string' ? n.text : '') + (Array.isArray(n.content) ? n.content.map((c) => nodeText(c as Node)).join('') : '')

// The editor tree of a version's content, flattened to headings and lines.
const linesOf = (content: unknown) => {
  const lines: { heading: boolean; text: string }[] = []
  const visit = (node: unknown): void => {
    if (!node || typeof node !== 'object') return
    if (Array.isArray(node)) {
      node.forEach(visit)
      return
    }
    const n = node as Node
    if (n.type === 'heading' || n.type === 'paragraph' || n.type === 'listItem') {
      lines.push({ heading: n.type === 'heading', text: nodeText(n).trim() })
      return
    }
    visit(n.content)
  }
  visit(content)
  return lines
}

const sectionOf = (label: string): Section => {
  const key = label
    .trim()
    .replace(/[:：]\s*$/, '')
    .toLowerCase()
  const found = (Object.keys(SECTION_ALIASES) as (keyof typeof SECTION_ALIASES)[]).find((k) => (SECTION_ALIASES[k] as readonly string[]).includes(key))
  return found ?? 'skip'
}

const ymLabel = (ym: string) => {
  const [y, m] = ym.split('-')
  return `${y}년 ${Number(m)}월`
}

const careerOf = (line: string): ProfileCareer => {
  const [company = '', role = '', start = '', end = '', description = ''] = line.split('|').map((part) => part.trim())
  if (!company || !role) return { company: line.trim(), role: line.trim(), period: '', description: '', ended: false }
  const from = ISO_DATE.test(start) ? start : ''
  const to = ISO_DATE.test(end) ? end : ''
  return { company, role, period: from ? `${ymLabel(from)} – ${to ? ymLabel(to) : DOC_VIEWER_COPY.present}` : '', description, ended: to !== '' }
}

export const bodyOf = (content: unknown, blocks: { text: string }[] = []): DocBody => {
  const buckets: Record<Exclude<Section, 'skip'>, string[]> = { headline: [], intro: [], careers: [], skills: [] }
  let current: Section = 'intro'
  for (const line of linesOf(content)) {
    if (line.heading) {
      current = sectionOf(line.text)
      continue
    }
    const text = line.text.replace(/^•\s*/, '').trim()
    if (text && current !== 'skip') buckets[current].push(text)
  }
  return {
    headline: buckets.headline.join('\n'),
    // fo-mobile: a document with no intro section reads its blocks as the intro.
    intro:
      buckets.intro.join('\n') ||
      blocks
        .map((b) => b.text)
        .filter(Boolean)
        .join('\n'),
    careers: buckets.careers.map(careerOf),
    skills: buckets.skills
      .flatMap((line) => line.split(/[,·\u3001]/))
      .map((skill) => skill.trim())
      .filter(Boolean),
  }
}

// ---- what a screen draws ----

// fo-mobile JOB_CATEGORIES (push-fe api-client labels) and tenureLabel, for the badge under a Push document's name.
const JOB_LABELS: Record<string, string> = {
  dev: '개발',
  data: '데이터',
  design: '디자인',
  plan: '기획',
  marketing: '마케팅',
  sales: '영업',
  hr: '인사',
  ops: '경영지원',
}
export const jobTenureLine = (category: string | null | undefined, years: number | null | undefined) =>
  [JOB_LABELS[category ?? ''] ?? '', years == null ? '' : years <= 0 ? '신입' : `${years}년차`].filter(Boolean).join(' · ')

// fo-mobile absoluteUrl: a picture off the API origin is another person's choice and is not loaded.
export const avatarSrc = (url: string | null | undefined, apiBase: string): string => {
  if (!url) return ''
  try {
    const base = new URL(apiBase)
    const resolved = new URL(url, base)
    return (resolved.protocol === 'http:' || resolved.protocol === 'https:') && resolved.origin === base.origin ? resolved.href : ''
  } catch {
    return ''
  }
}

export type DocWho = { name: string; avatar: string; jobLine: string }

export type DocView = {
  found: boolean
  kind: string
  id: string
  // The name a person sees: a file without its extension, a Push document by its title.
  title: string
  // The name the share sheet and the saved file use.
  fileName: string
  deleteBody: string
  // A Push document only: its posting decides the menu and the bar, the job says it is still being made, the rest is its body.
  hasPosting: boolean
  // Where its posting opens: the Push app first, the web page when that fails; empty when it has no posting or the posting is not in the first page of applications.
  postingApp: string
  postingWeb: string
  making: boolean
  // The job that makes it ended without a body (failed, dead or cancelled): the empty page says so instead of looking like an empty profile.
  makeFailed: boolean
  name: string
  // The person's picture (empty: their first letter shows) and the job and years badge.
  avatar: string
  jobLine: string
  headline: string
  intro: string
  careers: ProfileCareer[]
  skills: string[]
}

const noBody = {
  hasPosting: false,
  postingApp: '',
  postingWeb: '',
  making: false,
  makeFailed: false,
  name: '',
  avatar: '',
  jobLine: '',
  headline: '',
  intro: '',
  careers: [],
  skills: [],
}

export const missingDoc = (kind: string, id: string): DocView => ({
  found: false,
  kind,
  id,
  title: '',
  fileName: '',
  deleteBody: '',
  ...noBody,
})

export const fileView = (id: string, fileName: string): DocView => ({
  found: true,
  kind: 'file',
  id,
  title: displayName(fileName),
  fileName,
  deleteBody: deleteDocBody(fileName),
  ...noBody,
})

export const documentView = (
  id: string,
  title: string,
  hasPosting: boolean,
  posting: { app: string; web: string } | null,
  making: boolean,
  makeFailed: boolean,
  who: DocWho,
  body: DocBody,
): DocView => ({
  found: true,
  kind: 'document',
  id,
  title,
  fileName: title,
  deleteBody: deleteDocBody(title),
  hasPosting,
  postingApp: posting?.app ?? '',
  postingWeb: posting?.web ?? '',
  making,
  makeFailed,
  name: who.name,
  avatar: who.avatar,
  jobLine: who.jobLine,
  headline: body.headline,
  intro: body.intro,
  careers: body.careers,
  skills: body.skills,
})

export const DELETE_DOC_COPY = {
  title: '이 서류를 삭제할까요?',
  confirm: '삭제',
  cancel: '취소',
  toast: '서류를 삭제했어요',
  undo: '되돌리기',
  failed: '서류를 삭제하지 못했어요',
} as const

// The paper of a file: read on its own so the name and the buttons show while it loads.
// 'none' is a file the server cannot read a draft from (fo-mobile's 미리보기는 곧 볼 수 있어요); 'failed' is a read that went wrong and can be tried again.
// `pageCount` is the file's (fo-mobile pageCounter `1 / n`); 0 when it is not known, and the counter stays hidden.
export type DocPreview = { state: 'ready' | 'none' | 'failed'; pageCount: number; preview: PreviewView }
export const previewReply = (state: DocPreview['state'], draft: ProfileDraftWire | null = null, pageCount = 0, contact = ''): DocPreview => ({
  state,
  pageCount: state === 'ready' ? pageCount : 0,
  preview: draft ? previewOf(draft, contact) : emptyPreview,
})

const CONTACT_LINK_KINDS = ['github', 'portfolio', 'blog']
const bareUrl = (url: string) =>
  url
    .replace(/^https?:\/\//i, '')
    .replace(/^www\./i, '')
    .replace(/\/+$/, '')
// The paper's contact line: the profile's contact, then one profile link, GitHub first (fo-mobile ResumePaper email · link).
export const paperContact = (contact: string | null | undefined, links: { kind: string; url: string }[]) => {
  const link = CONTACT_LINK_KINDS.map((kind) => links.find((l) => l.kind === kind)).find(Boolean)
  return previewContact(contact?.trim() || null, link ? [bareUrl(link.url)] : [])
}

export const PUSH_DOC_ACTIONS = {
  editBasic: '기본 정보 편집',
  export: '내보내기',
  posting: '공고 보기',
  setBase: '기본 프로필로 설정',
  setBaseBody: '허브에 보이는 내 프로필(기본)이 이 지원용 프로필의 내용으로 바뀌어요.',
  setBaseConfirm: '적용',
  setBaseFailed: '기본 프로필로 바꾸지 못했어요',
  previewFailed: '미리보기를 불러오지 못했어요',
  retry: '다시 시도',
} as const

// A title counts what a person sees: one code point each (fo-mobile titleLength).
export const titleInfo = (text: string) => {
  const count = Array.from(text.trim()).length
  return { count, over: count > DOC_TITLE_MAX }
}
