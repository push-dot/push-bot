// fo-mobile features/chat utils/material-picker.ts, quick-start-data.ts (9d2047a4): the 자료 고르기 sheet's two lists,
// the uploaded files and the bookmarked postings, each row a title and a meta line. A pick adds its title to the draft.
import { displayName, type PostingWire } from './items'

export type PickRow = { id: string; title: string; meta: string }
export type PickSection = { title: string; rows: PickRow[] }

export type PickDoc = { id: string; fileName: string; size: number; createdAt: string }
export type PickPosting = PostingWire & { deadline?: string | null }

const BYTES_PER_KB = 1000
const BYTES_PER_MB = 1_000_000
const DAY_MS = 86_400_000

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()

/** fo-mobile dday: D-n before the deadline, D-Day on it, 마감 after. */
export const dday = (iso: string, now: Date) => {
  const n = Math.round((startOfDay(new Date(iso)) - startOfDay(now)) / DAY_MS)
  return n > 0 ? `D-${n}` : n === 0 ? 'D-Day' : '마감'
}

/** @push/shared careerLabel. */
const careerLabel = (p: { careerMin: number; careerMax: number | null }) =>
  p.careerMin === 0 && !p.careerMax ? '신입' : p.careerMax ? `${p.careerMin}–${p.careerMax}년` : `${p.careerMin}년+`

export const docMeta = (d: Pick<PickDoc, 'size' | 'createdAt'>) => {
  const at = new Date(d.createdAt)
  const size = d.size >= BYTES_PER_MB ? `${(d.size / BYTES_PER_MB).toFixed(1)}MB` : `${Math.max(1, Math.round(d.size / BYTES_PER_KB))}KB`
  return `${size} · ${at.getMonth() + 1}월 ${at.getDate()}일`
}

export const postingMeta = (p: PickPosting, now: Date) =>
  [p.location, p.careerMin === 0 && !p.careerMax ? careerLabel(p) : `경력 ${careerLabel(p)}`, p.deadline && dday(p.deadline, now)].filter(Boolean).join(' · ')

/** fo-mobile SECTION_LABEL doc and bookmark. */
export const PICK_SECTION_TITLES = { docs: '서류', bookmarks: '북마크' } as const

export const docRows = (docs: PickDoc[]): PickRow[] => docs.map((d) => ({ id: d.id, title: displayName(d.fileName), meta: docMeta(d) }))

export const postingRows = (postings: PickPosting[], now: Date): PickRow[] =>
  postings.map((p) => ({ id: p.id, title: `${p.company} · ${p.title}`, meta: postingMeta(p, now) }))

export const pickSections = (docs: PickDoc[], postings: PickPosting[], now: Date): PickSection[] => [
  { title: PICK_SECTION_TITLES.docs, rows: docRows(docs) },
  { title: PICK_SECTION_TITLES.bookmarks, rows: postingRows(postings, now) },
]

/** fo-mobile withMaterial: a pick joins the draft after a space. */
export const withMaterial = (draft: string, text: string) => (draft ? `${draft} ${text}` : text)
