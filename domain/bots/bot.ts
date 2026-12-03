import type * as C from '../../data/api/contract/bot-contract'
import { keepHangulWords } from '../text'
import {
  FAILED_LINE,
  HOME_MENU,
  LIVE_POLL_MS,
  MASCOT_LABEL,
  MASCOT_SPOKEN,
  PUSH_MENU_KEYS,
  ROW_TIME_DAY_MS,
  ROW_TIME_HOUR_MS,
  ROW_TIME_MINUTE_MS,
  T,
  UNMUTE_LABEL,
} from './copy'
import { colorOf, type Palette, paletteOf } from './palette'

export type MascotState = 'help' | 'done' | 'work' | 'think' | 'idle'

export type Activity =
  | { phase: 'idle' }
  | { phase: 'queued'; ahead: number }
  | { phase: 'thinking'; label: string | null }
  | { phase: 'working'; label: string }
  | { phase: 'waiting'; cardTitle: string }

export type Bot = {
  id: string
  kind: C.BotKind
  name: string
  color: C.BotColor | null
  postingId: string | null
  muted: boolean
  revision: number
  lastActivityAt: Date
  lastPreview: string
  unread: boolean
  activity: Activity
  failed: boolean
}

export const dateOf = (iso: string): Date | null => {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? null : d
}

export const dayOf = (value: string | null): Date | null => {
  if (value === null) return null
  const day = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value)
  return day ? new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3])) : dateOf(value)
}

const activityOf = (a: C.BotActivity | null): Activity | null => {
  if (a === null) return { phase: 'idle' }
  if (!dateOf(a.since)) return null
  switch (a.phase) {
    case 'queued':
      return { phase: 'queued', ahead: a.ahead }
    case 'thinking':
      return { phase: 'thinking', label: a.label }
    case 'working':
      return { phase: 'working', label: a.label }
    case 'waiting':
      return { phase: 'waiting', cardTitle: a.cardTitle }
  }
}

/** Null when the server sent a date or activity this app cannot read, so one bad row does not hide the list. */
export const toBot = (dto: C.Bot): Bot | null => {
  const lastActivityAt = dateOf(dto.lastActivityAt)
  const activity = activityOf(dto.activity)
  if (!lastActivityAt || !activity) return null
  return {
    id: dto.id,
    kind: dto.kind,
    name: dto.displayName,
    color: dto.kind === 'push' ? null : colorOf(dto.color),
    postingId: dto.postingId,
    muted: dto.notificationsMuted,
    revision: dto.revision,
    lastActivityAt,
    lastPreview: dto.lastMessage?.preview ?? '',
    unread: dto.unread,
    activity,
    failed: dto.outcome?.kind === 'failed',
  }
}

export const toBots = (dtos: readonly C.Bot[]): Bot[] => dtos.flatMap((dto) => toBot(dto) ?? [])

export const mascotOf = (bot: Pick<Bot, 'activity' | 'failed' | 'unread'>): MascotState => {
  const { phase } = bot.activity
  if (phase === 'waiting' || bot.failed) return 'help'
  if (bot.unread) return 'done'
  if (phase === 'working') return 'work'
  if (phase === 'thinking' || phase === 'queued') return 'think'
  return 'idle'
}

const lineOf = (bot: Bot): string => {
  const a = bot.activity
  if (a.phase === 'waiting') return a.cardTitle
  if (a.phase === 'working') return a.label
  if (a.phase === 'thinking' && a.label) return a.label
  if (a.phase === 'idle' && bot.failed) return FAILED_LINE
  return bot.lastPreview
}

export const rowTime = (at: Date, now: Date): string => {
  const diff = Math.max(0, now.getTime() - at.getTime())
  if (diff < ROW_TIME_MINUTE_MS) return T.now
  if (diff < ROW_TIME_HOUR_MS) return `${Math.floor(diff / ROW_TIME_MINUTE_MS)}${T.minutesAgo}`
  if (diff < ROW_TIME_DAY_MS) return `${Math.floor(diff / ROW_TIME_HOUR_MS)}${T.hoursAgo}`
  if (diff < 2 * ROW_TIME_DAY_MS) return T.yesterday
  const day = `${at.getMonth() + 1}${T.month}${at.getDate()}${T.day}`
  return at.getFullYear() === now.getFullYear() ? day : `${at.getFullYear()}. ${at.getMonth() + 1}. ${at.getDate()}.`
}

export type BotRow = {
  id: string
  name: string
  push: boolean
  mascot: MascotState
  unreadDot: boolean
  /** What the row shows once read: fo-mobile clears `unread` and the mascot follows the activity. */
  readMascot: MascotState
  readA11y: string
  line: string
  time: string
  a11y: string
  muted: boolean
  revision: number
  body: string
  foldDark: string
  foldLight: string
}

const a11yOf = (bot: Bot, mascot: MascotState, line: string, time: string) =>
  bot.kind === 'push'
    ? `${bot.name}, ${MASCOT_LABEL[mascot]}`
    : [`${bot.name}${T.botSuffix}`, MASCOT_SPOKEN[mascot], line, time].filter((p) => p !== '').join(', ')

export const botRow = (bot: Bot, now: Date): BotRow => {
  const mascot = mascotOf(bot)
  const readMascot = mascotOf({ ...bot, unread: false })
  const line = lineOf(bot)
  const time = rowTime(bot.lastActivityAt, now)
  const palette: Palette = paletteOf(bot.color ?? 'push')
  return {
    id: bot.id,
    name: bot.name,
    push: bot.kind === 'push',
    mascot,
    unreadDot: mascot === 'done',
    readMascot,
    readA11y: a11yOf(bot, readMascot, line, time),
    line: keepHangulWords(line),
    time,
    a11y: a11yOf(bot, mascot, line, time),
    muted: bot.muted,
    revision: bot.revision,
    ...palette,
  }
}

export type HomeView = { push: BotRow | null; companies: BotRow[] }

export const homeView = (bots: readonly Bot[], now: Date): HomeView => {
  const push = bots.find((b) => b.kind === 'push')
  return { push: push ? botRow(push, now) : null, companies: bots.filter((b) => b.kind !== 'push').map((b) => botRow(b, now)) }
}

export type MenuItem = { key: (typeof HOME_MENU)[number]['key']; label: string; destructive: boolean }

export const menuOf = (kind: C.BotKind, muted: boolean): MenuItem[] =>
  HOME_MENU.filter((item) => kind === 'company' || (PUSH_MENU_KEYS as readonly string[]).includes(item.key)).map((item) =>
    item.key === 'mute' && muted ? { ...item, label: UNMUTE_LABEL } : { ...item },
  )

const RUNNING = new Set<Activity['phase']>(['queued', 'thinking', 'working'])

/** Poll while a bot runs; the home keeps its list fresh without a stream. */
export const pollMsOf = (bots: readonly Bot[]): number | null => (bots.some((b) => RUNNING.has(b.activity.phase)) ? LIVE_POLL_MS : null)
