import type { AppNotification } from '../../data/api/wire'
import { notificationDestination, pathOf } from '../routing'
import { keepHangulWords } from '../text'
import { dateOf } from './bot'
import { T } from './copy'

const DAY_MS = 86_400_000
const WEEK_DAYS = 7
const MINUTE_MS = 60_000
const HALF_DAY = 12
const RELATIVE_HOURS_UNTIL_MIN = 180
const GROUPS = ['오늘', '이번 주', '이전'] as const
export const DEADLINE_TITLE = '마감 임박 공고'
export const UNREAD_PREFIX = '안 읽음, '

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
const daysAgo = (t: Date, now: Date) => Math.round((startOfDay(now) - startOfDay(t)) / DAY_MS)

// Copied from fo-mobile features/notifications/utils/format.ts.
export const timeLabel = (iso: string, now: Date) => {
  const t = dateOf(iso)
  if (!t) return ''
  const min = Math.floor((now.getTime() - t.getTime()) / MINUTE_MS)
  const days = daysAgo(t, now)
  if (days === 0) {
    if (min < 1) return T.now
    if (min < 60) return `${min}${T.minutesAgo}`
    if (min < RELATIVE_HOURS_UNTIL_MIN) return `${Math.floor(min / 60)}${T.hoursAgo}`
    const h = t.getHours()
    return `${h < HALF_DAY ? T.am : T.pm} ${h % HALF_DAY || HALF_DAY}:${String(t.getMinutes()).padStart(2, '0')}`
  }
  if (days === 1) return T.yesterday
  return `${t.getMonth() + 1}월 ${t.getDate()}${T.day}`
}

const groupOf = (iso: string, now: Date) => {
  const t = dateOf(iso)
  const days = t ? daysAgo(t, now) : Number.POSITIVE_INFINITY
  return days === 0 ? GROUPS[0] : days < WEEK_DAYS ? GROUPS[1] : GROUPS[2]
}

export type NotificationRow = {
  id: string
  group: string
  groupStart: boolean
  title: string
  body: string
  time: string
  unread: boolean
  a11y: string
  /** 'posting' leaves the app (the view opens appUrl, then webUrl); anything else opens `path`, '' stays put. */
  targetKind: 'posting' | 'route' | 'none'
  targetId: string
  path: string
}

export const notificationRows = (items: readonly AppNotification[], now: Date): NotificationRow[] => {
  const rows = GROUPS.flatMap((group) =>
    items
      .filter((n) => groupOf(n.createdAt, now) === group)
      .map((n, i): NotificationRow => {
        const title = n.type === 'DEADLINE' ? DEADLINE_TITLE : n.title
        const time = timeLabel(n.createdAt, now)
        const dest = notificationDestination(n)
        return {
          id: n.id,
          group,
          groupStart: i === 0,
          title: keepHangulWords(title),
          body: keepHangulWords(n.body),
          time,
          unread: !n.readAt,
          a11y: `${n.readAt ? '' : UNREAD_PREFIX}${title}, ${n.body}, ${time}`,
          targetKind: dest.kind === 'posting' ? 'posting' : dest.kind === 'none' ? 'none' : 'route',
          targetId: dest.kind === 'posting' ? dest.id : '',
          path: pathOf(dest),
        }
      }),
  )
  return rows
}

export const unreadCount = (items: readonly AppNotification[]) => items.filter((n) => !n.readAt).length

export const bellLabel = (unread: number) => (unread ? `알림 ${unread}${T.count}` : '알림')
