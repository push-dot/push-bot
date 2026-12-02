import { type Application, brandColor, stageBadge, stageSolid } from '../applications'
import { careerLine } from '../bots/create'
import { timeLabel } from '../bots/notifications'

// fo-mobile features/chat api/schemas.ts QS_DATA (9d2047a4): the rows each quick start lists, from the lists the server answers.
export type PostingWire = { id: string; company: string; title: string; location: string; careerMin: number; careerMax: number | null }
export type OfferWire = {
  id: string
  status: string
  message: string
  createdAt: string
  sender: { displayName: string }
  posting: { company: string; title: string } | null
}
export type PersonWire = { userId: string; displayName: string; headline: string }
export type DocWire = { id: string; fileName: string }

const FILE_EXTENSION = /(?<=.)\.(pdf|docx?|hwpx?|pptx?|xlsx?|txt|md|png|jpe?g)$/i

/** fo-mobile displayName: the file name without its extension. */
export const displayName = (fileName: string) => fileName.replace(FILE_EXTENSION, '')

export type QsItem = {
  id: string
  over: string
  title: string
  sub: string
  meta: string
  body: string
  badge: string
  solid: boolean
  /** The first letter of the company or person, drawn in `color`. */
  mark: string
  color: string
  seg: number
  selected: boolean
}

export type QsSources = {
  bookmarks?: PostingWire[]
  recent?: PostingWire[]
  applications?: Application[]
  offers?: OfferWire[]
  follows?: PersonWire[]
  profile?: { careers: unknown[]; skills: string[] } | null
}

export type QsData = { segments: string[]; items: QsItem[]; empties: string[] }

export const HUB_DOC = '허브 프로필'
export const HUB_DOC_ID = 'hub-profile'
const NEW_OFFER = '새 제안'
const ACTIVE_STAGES = new Set(['APPLIED', 'SCREENING', 'INTERVIEW', 'OFFER'])
const PRESELECT_STAGES = new Set(['APPLIED', 'SCREENING', 'INTERVIEW'])

const blank = { over: '', sub: '', meta: '', body: '', badge: '', solid: false, mark: '', color: '', seg: 0, selected: false }
const item = (id: string, title: string, extra: Partial<QsItem> = {}): QsItem => ({ ...blank, id, title, ...extra })

const job = (p: { id: string; company: string; title: string }, extra: Partial<QsItem> = {}) =>
  item(p.id, p.title, { over: p.company, mark: [...p.company][0] ?? '', color: brandColor(p.company), ...extra })

const person = (id: string, name: string, extra: Partial<QsItem> = {}) => item(id, name, { mark: [...name].slice(-2).join(''), color: '#1B1F26', ...extra })

const where = (p: PostingWire) => [p.location, careerLine(p.careerMin, p.careerMax)].filter(Boolean).join(' · ')

// A row in the second segment repeats one of the first: only the first copy is preselected, so a pick counts once.
const withSeg = (items: QsItem[], seg: number) => items.map((i) => ({ ...i, seg, selected: false }))

const fitData = (s: QsSources): QsData => {
  const items = (s.bookmarks ?? []).map((p, i) => job(p, { sub: where(p), selected: i === 0 }))
  const base = { segments: [`북마크 ${items.length}`], items, empties: [''] }
  if (!s.recent) return base
  return {
    segments: [...base.segments, '최근 본 공고'],
    items: [
      ...items,
      ...withSeg(
        s.recent.map((p) => job(p, { sub: where(p) })),
        1,
      ),
    ],
    empties: ['', '최근 본 공고가 없어요.'],
  }
}

const BUILDERS: Record<string, (s: QsSources, now: Date) => QsData> = {
  gap: fitData,
  fit: fitData,
  boost: (s) => ({ segments: [], empties: [], items: (s.bookmarks ?? []).map((p, i) => job(p, { sub: where(p), selected: i === 0 })) }),
  status: (s) => {
    const all = (s.applications ?? []).map((a) => ({
      active: ACTIVE_STAGES.has(a.stage),
      row: job(a, { badge: stageBadge(a.stage), solid: stageSolid(a.stage), selected: PRESELECT_STAGES.has(a.stage) }),
    }))
    const active = all.filter((x) => x.active).map((x) => x.row)
    return {
      segments: [`진행 중 ${active.length}`, `전체 ${all.length}`],
      empties: ['', ''],
      items: [
        ...active,
        ...withSeg(
          all.map((x) => x.row),
          1,
        ),
      ],
    }
  },
  reply: (s, now) => ({
    segments: [],
    empties: [],
    items: (s.offers ?? [])
      .filter((o) => o.status === 'SENT' || o.status === 'READ')
      .map((o) =>
        person(o.id, o.sender.displayName, {
          sub: o.posting ? `${o.posting.company} · ${o.posting.title}` : '',
          badge: o.status === 'SENT' ? NEW_OFFER : '',
          meta: timeLabel(o.createdAt, now),
          body: o.message,
        }),
      ),
  }),
  coffee: (s) => ({
    segments: [],
    empties: [],
    items: (s.follows ?? []).map((p, i) => person(p.userId, p.displayName, { sub: p.headline, selected: i === 0 })),
  }),
  hub: (s) => ({
    segments: [],
    empties: [],
    items: [
      item('headline', '헤드라인', { sub: '한 줄 소개', selected: true }),
      item('intro', '소개', { sub: '3~4문장', selected: true }),
      item('careers', '경력', { sub: s.profile ? `${s.profile.careers.length}건` : '' }),
      item('skills', '기술 스택', { sub: s.profile ? `${s.profile.skills.length}개` : '' }),
    ],
  }),
}

/** The sources each key reads (fo-mobile QS_NEEDS); a key that is not here reads nothing. */
export const NEEDS: Record<string, (keyof QsSources)[]> = {
  gap: ['bookmarks', 'recent'],
  fit: ['bookmarks', 'recent'],
  boost: ['bookmarks'],
  status: ['applications'],
  reply: ['offers'],
  coffee: ['follows'],
  hub: ['profile'],
}

/** The rows an id list names, once each, in list order. */
export const pickedOf = (items: QsItem[], ids: string[]) => ids.flatMap((id) => items.find((i) => i.id === id) ?? [])

export const itemsOf = (key: string, sources: QsSources, now: Date): QsData => BUILDERS[key]?.(sources, now) ?? { segments: [], items: [], empties: [] }

/** The documents a quick start can pick: the hub profile first, then the files the user uploaded. */
export const docChoices = (docs: DocWire[]): { id: string; name: string }[] => [
  { id: HUB_DOC_ID, name: HUB_DOC },
  ...docs.map((d) => ({ id: d.id, name: displayName(d.fileName) })),
]
