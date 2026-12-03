import type * as C from '../../data/api/contract/bot-contract'
import { DomainError } from '../errors'
import { keepHangulWords } from '../text'
import { SCHEDULE_LIMIT_DEFAULT, SCHEDULE_PROMPT_MAX, T, WEEKDAY_NAMES } from './copy'

const HALF_DAY = 12
export const SCHEDULE_DEFAULT_HOUR = 9
export const SCHEDULE_DEFAULT_WEEKDAY = 1

export const hourLabel = (hour: number) => `${hour < HALF_DAY ? T.am : T.pm} ${hour % HALF_DAY === 0 ? HALF_DAY : hour % HALF_DAY}${T.hourUnit}`

export const scheduleTiming = ({ cadence, hour, weekday }: Pick<C.BotSchedule, 'cadence' | 'hour' | 'weekday'>) => {
  if (cadence === 'WEEKLY') return `${T.weekly}${WEEKDAY_NAMES[weekday ?? 1]}${T.weekday}${hourLabel(hour)}`
  return `${cadence === 'DAILY' ? T.daily : T.weekdays} ${hourLabel(hour)}`
}

export const scheduleErrorLine = (code: string | null) => (code === null ? '' : code === 'BOT_BUSY' ? T.busySkipped : T.runFailed)

export type ScheduleRow = { id: string; prompt: string; timing: string; error: string; enabled: boolean }

export const scheduleRow = (s: C.BotSchedule): ScheduleRow => ({
  id: s.id,
  prompt: keepHangulWords(s.prompt),
  timing: scheduleTiming(s),
  error: keepHangulWords(scheduleErrorLine(s.lastError)),
  enabled: s.enabled,
})

export const scheduleSaveError = (error: unknown): string => {
  if (!(error instanceof DomainError)) return T.scheduleFailed
  const { code, details } = error.failure
  const limit = details?.limit
  if (code === 'SCHEDULE_LIMIT') return `${T.scheduleLimitHead}${Number.isInteger(limit) ? limit : SCHEDULE_LIMIT_DEFAULT}${T.scheduleLimitTail}`
  return code === 'CONSENT_REQUIRED' ? T.consentRequired : T.scheduleFailed
}

export type ScheduleDraft = { prompt: string; cadence: C.BotScheduleCadence; hour: number; weekday: number }

/** Null while the draft cannot be saved: empty or longer than the server's limit. */
export const scheduleBody = (draft: ScheduleDraft): C.CreateBotScheduleBody | null => {
  const prompt = draft.prompt.trim()
  if (prompt.length === 0 || prompt.length > SCHEDULE_PROMPT_MAX) return null
  return { prompt, cadence: draft.cadence, hour: draft.hour, ...(draft.cadence === 'WEEKLY' ? { weekday: draft.weekday } : {}) }
}
