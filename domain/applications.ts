import { isWebUrl } from './materials'

export type ApplicationStage = 'DISCOVERED' | 'PREPARING' | 'READY' | 'APPLIED' | 'SCREENING' | 'INTERVIEW' | 'OFFER' | 'ACCEPTED' | 'REJECTED' | 'WITHDRAWN'

// GET applications row (push-fe packages/api-client types.ts `Application`).
export type Application = {
  id: string
  jobId: string
  // The posting's own id (push-be appDto). `jobId` is the jobs row, which no posting link accepts; older servers send only that.
  postingId?: string | null
  // The job's original link (push-be #497), http(s) only. Older servers send none.
  sourceUrl?: string | null
  company: string
  title: string
  stage: ApplicationStage
  appliedAt: string | null
  createdAt: string
}

export type ApplicationRow = {
  id: string
  postingId: string
  // The original link of an application that has no posting, '' when it has none: the row opens it in the browser.
  sourceUrl: string
  initial: string
  brand: string
  title: string
  meta: string
  badge: string
  solid: boolean
  label: string
}

// push-fe labels/stage-badge.ts. Rejected and withdrawn share one badge copy.
const BADGE_BY_STAGE: Record<ApplicationStage, string> = {
  DISCOVERED: '준비 중',
  PREPARING: '준비 중',
  READY: '준비 중',
  APPLIED: '지원함',
  SCREENING: '서류',
  INTERVIEW: '면접',
  OFFER: '합격',
  ACCEPTED: '합격',
  REJECTED: '불합격',
  WITHDRAWN: '불합격',
}

const NOT_SENT: ReadonlySet<ApplicationStage> = new Set(['DISCOVERED', 'PREPARING', 'READY'])

// push-fe packages/shared brand-of.ts
const BOARD_PALETTE = [
  '#1F3A8A',
  '#862E9C',
  '#343A40',
  '#2B8A3E',
  '#E67700',
  '#C2255C',
  '#364FC7',
  '#1864AB',
  '#0C8599',
  '#5F3DC4',
  '#495057',
  '#D9480F',
  '#3B5BDB',
  '#E8590C',
  '#2F9E44',
]

// `null` is an application made from a pasted or imported job: it has no posting, and its jobs row id opens none.
// Only a server that sends no `postingId` at all (before push-be #495) is read by `jobId`.
export const postingIdOf = (a: { jobId: string; postingId?: string | null }) => (a.postingId === undefined ? a.jobId : (a.postingId ?? ''))

// The list answers the link, so a row knows from the start whether it opens anything. A stored address that is not http(s) is no link.
export const sourceUrlOf = (a: { sourceUrl?: string | null }) => (a.sourceUrl && isWebUrl(a.sourceUrl) ? a.sourceUrl : '')

export const stageBadge = (stage: ApplicationStage) => BADGE_BY_STAGE[stage]

export const stageSolid = (stage: ApplicationStage) => stage === 'OFFER' || stage === 'ACCEPTED'

export const appliedOnly = (list: Application[]) => list.filter((a) => a.appliedAt != null || !NOT_SENT.has(a.stage))

// charCodeAt as push-fe: a character outside the BMP counts its high surrogate only.
export const brandColor = (name: string) => {
  const sum = [...name].reduce((total, ch) => total + ch.charCodeAt(0), 0)
  return BOARD_PALETTE[sum % BOARD_PALETTE.length] as string
}

export const monthDay = (iso: string | null) => {
  if (!iso) return ''
  const [, month, day] = iso.slice(0, 10).split('-').map(Number)
  return month && day ? `${month}월 ${day}일` : ''
}

export const rowOf = (a: Application): ApplicationRow => {
  const badge = stageBadge(a.stage)
  return {
    id: a.id,
    postingId: postingIdOf(a),
    sourceUrl: sourceUrlOf(a),
    initial: [...a.company][0] ?? '',
    brand: brandColor(a.company),
    title: a.title,
    meta: `${a.company} · ${monthDay(a.appliedAt ?? a.createdAt)}`,
    badge,
    solid: stageSolid(a.stage),
    label: `${a.company} ${a.title} ${badge}`,
  }
}
