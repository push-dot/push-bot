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
export const renamedFileName = (next: string, fileName: string) => `${next}${extensionOf(fileName)}`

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

// fo-mobile toResumeDraft: the draft has no page count, e-mail, projects or career text, so the paper shows its placeholder bars for them.
export const previewOf = (d: ProfileDraftWire): PreviewView => ({
  has: true,
  label: `${d.displayName}${DOC_VIEWER_COPY.previewSuffix}`,
  name: d.displayName,
  contact: previewContact(null, []),
  intro: d.intro,
  careers: d.careers.map((c) => ({ company: c.company, role: c.title, period: previewPeriod(c.start, c.end || null), bullets: '' })),
  projects: [],
  skills: d.skills.join(' · '),
})

// ---- what a screen draws ----

export type DocView = {
  found: boolean
  kind: string
  id: string
  // The name a person sees: a file without its extension, a Push document by its title.
  title: string
  // The name the share sheet and the saved file use.
  fileName: string
  deleteBody: string
  preview: PreviewView
}

export const missingDoc = (kind: string, id: string): DocView => ({ found: false, kind, id, title: '', fileName: '', deleteBody: '', preview: emptyPreview })

export const fileView = (id: string, fileName: string, draft: ProfileDraftWire | null): DocView => ({
  found: true,
  kind: 'file',
  id,
  title: displayName(fileName),
  fileName,
  deleteBody: deleteDocBody(fileName),
  preview: draft ? previewOf(draft) : emptyPreview,
})

export const documentView = (id: string, title: string): DocView => ({
  found: true,
  kind: 'document',
  id,
  title,
  fileName: title,
  deleteBody: deleteDocBody(title),
  preview: emptyPreview,
})

export const DELETE_DOC_COPY = {
  title: '이 서류를 삭제할까요?',
  confirm: '삭제',
  cancel: '취소',
  toast: '서류를 삭제했어요',
  undo: '되돌리기',
  failed: '서류를 삭제하지 못했어요',
} as const
