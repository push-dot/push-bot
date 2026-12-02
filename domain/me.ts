import { DomainError } from './errors'
export type PlanKey = 'FREE' | 'PRO' | 'ULTRA'

export const MICRO_CREDITS_PER_CREDIT = 6000
export const PERCENT_MAX = 100
export const MEMORY_MAX = 300
export const INVITE_LIMIT = 2
export const MINUTE_MS = 60_000
export const MINUTES_PER = { hour: 60, day: 1440 } as const

export const TONE_AS_IS = 'as_is'
export const TONES = [
  { key: 'as_is', label: '그대로' },
  { key: 'professional', label: '전문적인' },
  { key: 'confident', label: '자신감 있는' },
  { key: 'concise', label: '간결한' },
  { key: 'technical', label: '기술 중심' },
  { key: 'friendly', label: '친근한' },
] as const

export const ACCESS_MODES = [
  { key: 'ALWAYS_ASK', label: '항상 묻기' },
  { key: 'AUTO', label: '자동' },
  { key: 'BYPASS', label: '바로 실행' },
] as const
export const DEFAULT_ACCESS_MODE = 'AUTO'

export type BillingLike = {
  plan: PlanKey | null
  monthlyMicroCredits: number
  spentMicroCredits: number
  creditsRefillAt?: string
  paymentsEnabled?: boolean
  usageByBot?: { id: string; name: string; usedMicroCredits: number }[]
}

const toCredits = (micro: number) => Math.round(micro / MICRO_CREDITS_PER_CREDIT)

/** -1 when the plan has no monthly credits, so the view hides the usage row. */
export const usagePercent = (spentMicro: number, monthlyMicro: number) => {
  const total = toCredits(monthlyMicro)
  if (total <= 0) return -1
  return Math.min(PERCENT_MAX, Math.max(0, Math.round((toCredits(spentMicro) / total) * PERCENT_MAX)))
}

export type BotUsage = { name: string; percent: number }

export const usageByBot = (b: BillingLike): BotUsage[] => {
  const total = toCredits(b.monthlyMicroCredits)
  if (total <= 0) return []
  return (b.usageByBot ?? []).map((u) => ({
    name: u.name,
    percent: Math.min(PERCENT_MAX, Math.round((toCredits(u.usedMicroCredits) / total) * PERCENT_MAX)),
  }))
}

export const percentText = (n: number) => `${n}%`
export const usageLineText = (n: number) => `이번 달 사용량 ${percentText(n)}`
export const usagePlanText = (plan: string) => `${plan} · 이번 달`
export const tenureText = (years: number | null | undefined) => (years != null ? `${years}년차` : '연차')
export const countText = (n: number | undefined) => (n === undefined ? '' : `${n}개`)

export const monthDayText = (iso: string | undefined) => {
  const at = iso ? new Date(iso) : null
  return at && !Number.isNaN(at.getTime()) ? `${at.getMonth() + 1}월 ${at.getDate()}일` : ''
}
export const refillText = (day: string) => (day ? `${day}에 다시 채워져요.` : '')

export const agoText = (iso: string, now: number) => {
  const at = new Date(iso)
  const min = Math.floor((now - at.getTime()) / MINUTE_MS)
  if (Number.isNaN(min) || min < 1) return '방금'
  if (min < MINUTES_PER.hour) return `${min}분 전`
  if (min < MINUTES_PER.day) return `${Math.floor(min / MINUTES_PER.hour)}시간 전`
  if (min < MINUTES_PER.day * 2) return '어제'
  return `${at.getMonth() + 1}월 ${at.getDate()}일`
}

type CareerLike = { role: string; endedOn?: string | null }

export const currentRole = (p: { headline: string; careers: CareerLike[] }) => p.careers.find((c) => !c.endedOn)?.role ?? p.headline

export const toneLabel = (key: string) => {
  const tone = TONES.find((t) => t.key === key)
  return tone && tone.key !== TONE_AS_IS ? `${tone.label} 말투` : '그대로'
}

export const memoryDraft = (text: string, original: string) => {
  const next = text.trim()
  return next && next.length <= MEMORY_MAX && next !== original ? next : ''
}

export const skillsFromText = (text: string) => [
  ...new Set(
    text
      .split(/[,\n]/)
      .map((s) => s.trim())
      .filter(Boolean),
  ),
]

export const inviteLink = (code: string) => `pushbot://invite/${code}`

export const invitesLeftText = (left: number) => `남은 초대 ${left}개`

/** A phone as `01012345678` or `+821012345678` to the E.164 push-be expects; empty when it is no Korean mobile number. */
export const toE164 = (phone: string) => {
  const digits = phone.replace(/\D/g, '')
  const national = digits.startsWith('82') ? `0${digits.slice(2)}` : digits
  return /^01[016789]\d{7,8}$/.test(national) ? `+82${national.slice(1)}` : ''
}

export type Reply = { ok: boolean; error: string }

export const OK: Reply = { ok: true, error: '' }

export const REPLY_COPY = {
  network: '네트워크를 확인하고 다시 시도해 주세요.',
  later: '잠시 뒤에 다시 시도해 주세요.',
  reauth: '탈퇴는 로그인한 지 10분 안에만 할 수 있어요. 인증번호를 다시 받아 주세요.',
  codeWrong: '인증번호가 맞지 않아요. 다시 확인해 주세요.',
  inviteLimit: '초대 링크를 모두 만들었어요.',
  inviteClosed: '입장한 뒤에 초대 링크를 만들 수 있어요.',
  career: '기간은 2024.02 형식으로, 시작이 종료보다 앞서게 적어 주세요.',
  noPhone: '인증번호를 보낼 수 없어요. 계정에 등록된 전화번호를 확인해 주세요.',
  tenure: '연차는 0~20 사이 숫자로 적어 주세요.',
  deleteFailed: '탈퇴하지 못했어요. 잠시 후 다시 시도해 주세요.',
} as const

/** The reason a write failed, in words a person can act on. */
export const replyFor = (error: unknown, other: string = REPLY_COPY.later, invalid: string = REPLY_COPY.later): Reply => {
  const failure = error instanceof DomainError ? error.failure : null
  const code = failure?.code ?? ''
  if (code === 'REAUTH_REQUIRED') return { ok: false, error: REPLY_COPY.reauth }
  if (code === 'TENURE_INVALID') return { ok: false, error: REPLY_COPY.tenure }
  if (code === 'PHONE_MISSING') return { ok: false, error: REPLY_COPY.noPhone }
  if (code === 'CAREER_INVALID') return { ok: false, error: REPLY_COPY.career }
  if (code === 'INVITE_LIMIT') return { ok: false, error: REPLY_COPY.inviteLimit }
  if (code === 'BOT_ACCESS_REQUIRED') return { ok: false, error: REPLY_COPY.inviteClosed }
  if (failure?.kind === 'network') return { ok: false, error: REPLY_COPY.network }
  if (failure?.kind === 'rateLimited') return { ok: false, error: REPLY_COPY.later }
  if (failure?.kind === 'invalid') return { ok: false, error: invalid }
  return { ok: false, error: other }
}

export type Career = { company: string; role: string; startedOn: string; endedOn: string | null; description: string }

/** `2024.02`, `2024-2` or `2024/02` to `2024-02`; empty when it is not a year and month. */
export const parseYm = (text: string) => {
  const m = /^(\d{4})[.\-/\s]\s*(\d{1,2})$/.exec(text.trim())
  const month = m ? Number(m[2]) : 0
  return m && month >= 1 && month <= 12 ? `${m[1]}-${String(month).padStart(2, '0')}` : ''
}

export const ymText = (ym: string) => ym.replace('-', '.')

export const careerPeriod = (c: Pick<Career, 'startedOn' | 'endedOn'>) => `${ymText(c.startedOn)} – ${c.endedOn ? ymText(c.endedOn) : '현재'}`

export type CareerDraft = { company: string; role: string; start: string; end: string; current: boolean; description: string }

export const toCareerDraft = (c: Career): CareerDraft => ({
  company: c.company,
  role: c.role,
  start: ymText(c.startedOn),
  end: c.endedOn ? ymText(c.endedOn) : '',
  current: !c.endedOn,
  description: c.description,
})

/** Null when the company, role or period is missing or the months are not `YYYY.MM`. */
export const toCareer = (d: CareerDraft): Career | null => {
  const startedOn = parseYm(d.start)
  const endedOn = d.current ? null : parseYm(d.end)
  if (!d.company.trim() || !d.role.trim() || !startedOn || (!d.current && !endedOn)) return null
  if (endedOn && endedOn < startedOn) return null
  return { company: d.company.trim(), role: d.role.trim(), startedOn, endedOn, description: d.description.trim() }
}

export const careersFromDrafts = (drafts: CareerDraft[]) => {
  const careers = drafts.map(toCareer)
  return careers.every((c): c is Career => c !== null) ? careers : null
}

/** Whole years 0..20, `null` for an empty field, `undefined` for anything else. */
export const parseTenure = (text: string) => {
  if (text.trim() === '') return null
  const n = Number(text)
  return Number.isInteger(n) && n >= 0 && n <= 20 ? n : undefined
}
