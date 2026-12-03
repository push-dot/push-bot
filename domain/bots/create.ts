import type * as C from '../../data/api/contract/bot-contract'
import type { PostingWire } from '../../data/api/wire'
import { keepHangulWords } from '../text'
import { dayOf } from './bot'
import { EN_DASH, PLAN_ORDER, T } from './copy'

export type PostingFacts = { deadline: Date | null; careerMin: number | null; careerMax: number | null; location?: string | null }

const deadlineLine = (deadline: Date | null) => (deadline ? `${T.deadline}${deadline.getMonth() + 1}${T.month}${deadline.getDate()}${T.day}` : T.always)

export const careerLine = (min: number | null, max: number | null): string | null => {
  if (min === null) return null
  if (min === 0 && (max === null || max === 0)) return T.newcomer
  if (max === null) return `${T.career}${min}${T.yearsOrMore}`
  if (max === min) return min === 0 ? T.newcomer : `${T.career}${min}${T.years}`
  return `${T.career}${min}${EN_DASH}${max}${T.years}`
}

export const postingMeta = (facts: PostingFacts, withLocation = false): string => {
  const parts = [deadlineLine(facts.deadline)]
  const career = careerLine(facts.careerMin, facts.careerMax)
  if (career) parts.push(career)
  if (withLocation && facts.location) parts.push(facts.location)
  return parts.join(' · ')
}

/** A typed query is a link when it starts with http(s), or looks like a host and path. */
export const asLink = (query: string): string | null => {
  const value = query.trim()
  if (/^https?:\/\//i.test(value)) return value
  if (/\s/.test(value) || !value.includes('.') || !value.includes('/')) return null
  return `https://${value}`
}

export type PostingRow = { postingId: string; company: string; title: string; meta: string; line: string; host: string }

const lineOf = (company: string, title: string) => `${company} · ${title}`

export const postingRow = (p: Pick<PostingWire, 'id' | 'company' | 'title' | 'deadline' | 'careerMin' | 'careerMax'>): PostingRow => ({
  postingId: p.id,
  company: p.company,
  title: p.title,
  meta: postingMeta({ deadline: dayOf(p.deadline), careerMin: p.careerMin, careerMax: p.careerMax }),
  line: keepHangulWords(lineOf(p.company, p.title)),
  host: '',
})

export type LinkResult = { status: 'found'; row: PostingRow } | { status: 'notAPosting' }

export const linkResult = (dto: C.LinkPreview): LinkResult =>
  dto.status === 'found'
    ? {
        status: 'found',
        row: {
          postingId: dto.postingId,
          company: dto.company,
          title: dto.title,
          meta: postingMeta({ deadline: dayOf(dto.deadline), careerMin: dto.careerMin, careerMax: dto.careerMax, location: dto.location }, true),
          line: keepHangulWords(lineOf(dto.company, dto.title)),
          host: dto.host,
        },
      }
    : { status: 'notAPosting' }

export type LimitRow = { plan: string; value: string; current: boolean }
export type LimitCopy = { title: string; body: string; rows: LimitRow[] }

const countLabel = (max: number | null) => (max === null ? T.unlimited : `${max}${T.count}`)

export const limitCopy = (limit: C.BotLimit): LimitCopy => ({
  title: keepHangulWords(limit.max === null ? T.limitUnlimitedTitle : `${T.limitTitleHead}${limit.max}${T.limitTitleTail}`),
  body: keepHangulWords(limit.max === null ? T.limitUnlimitedBody : `${T.limitBodyHead}${limit.max}${T.limitBodyTail}`),
  rows: PLAN_ORDER.map((plan) => ({ plan, value: countLabel(limit.table[plan]), current: plan === limit.plan })),
})

export const colorA11y = (index: number) => `${T.color}${index + 1}`
