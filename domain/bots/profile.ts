import type * as C from '../../data/api/contract/bot-contract'
import { type Bot, dateOf, dayOf, toBot } from './bot'
import {
  ALLOWED_ROW,
  ALWAYS_LABEL,
  COLOR_ROW,
  COMPANIES_ROW,
  DELETE_ROW,
  FIT_LABEL,
  MATERIALS_LABEL,
  NOTIFY_LABEL,
  POSTING_LABEL,
  SCHEDULES_ROW,
  SITE_KIND,
  T,
} from './copy'

export type AllowedSite = { id: string; host: string; line: string }

export type Profile = {
  bot: Bot
  posting: { id: string; title: string; deadline: Date | null } | null
  fitScore: number | null
  materialCount: number | null
  allowedSites: AllowedSite[] | null
}

export const allowedLine = (at: Date, kind: keyof typeof SITE_KIND | 'other') =>
  [`${at.getMonth() + 1}${T.month}${at.getDate()}${T.day}${T.allowedTail}`, kind === 'other' ? '' : SITE_KIND[kind]].filter((p) => p !== '').join(' · ')

/** Null when the server's bot cannot be read; the screen shows its failed state. */
export const toProfile = (dto: C.BotDetail): Profile | null => {
  const bot = toBot(dto)
  if (!bot) return null
  return {
    bot,
    posting: dto.posting && { id: dto.posting.id, title: dto.posting.title, deadline: dayOf(dto.posting.deadline) },
    fitScore: dto.fit?.score ?? null,
    materialCount: dto.materialCount ?? null,
    allowedSites:
      dto.allowedSites?.flatMap((s) => {
        const at = dateOf(s.allowedAt)
        return at ? [{ id: s.id, host: s.host, line: allowedLine(at, s.kind === 'posting' || s.kind === 'company' ? s.kind : 'other') }] : []
      }) ?? null,
  }
}

export const deadlineValue = (deadline: Date | null) =>
  deadline === null ? ALWAYS_LABEL : `${deadline.getMonth() + 1}${T.month}${deadline.getDate()}${T.day}${T.deadlineTail}`

const countValue = (count: number) => `${count}${T.count}`

export type ProfileRowId = 'posting' | 'fit' | 'materials' | 'allowed' | 'companies' | 'schedules' | 'color' | 'notify' | 'delete'
export type ProfileRow = { id: ProfileRowId; label: string; value: string }

export type ProfileGroupsInput = {
  kind: C.BotKind
  hasPosting: boolean
  deadline: Date | null
  fitScore: number | null
  materialCount: number | null
  companyCount: number
  allowedCount: number
  scheduleCount: number | null
}

export const profileGroups = (i: ProfileGroupsInput): ProfileRow[][] => {
  const row = (id: ProfileRowId, label: string, value = ''): ProfileRow => ({ id, label, value })
  const facts: ProfileRow[] = []
  if (i.hasPosting) facts.push(row('posting', POSTING_LABEL, deadlineValue(i.deadline)))
  if (i.fitScore != null) facts.push(row('fit', FIT_LABEL, String(i.fitScore)))
  const docs: ProfileRow[] = []
  if (i.materialCount != null) docs.push(row('materials', MATERIALS_LABEL, countValue(i.materialCount)))
  if (i.allowedCount) docs.push(row('allowed', ALLOWED_ROW, countValue(i.allowedCount)))
  if (i.kind === 'push' && i.companyCount) docs.push(row('companies', COMPANIES_ROW, countValue(i.companyCount)))
  const prefs: ProfileRow[] = []
  if (i.scheduleCount !== null) prefs.push(row('schedules', SCHEDULES_ROW, countValue(i.scheduleCount)))
  if (i.kind === 'company') prefs.push(row('color', COLOR_ROW))
  prefs.push(row('notify', NOTIFY_LABEL))
  const groups = [facts, docs, prefs].filter((g) => g.length > 0)
  if (i.kind === 'company') groups.push([row('delete', DELETE_ROW)])
  return groups
}

export const companyNames = (bots: readonly Bot[]): string[] => [...new Set(bots.flatMap((b) => (b.kind === 'company' ? [b.name] : [])))]
