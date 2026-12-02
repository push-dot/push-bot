import type { AppNotification } from '../data/api/wire'
import { inviteCodeOf } from './bot-access'

/**
 * Every place a notification, a push tap or a pushbot:// link can send the person, in one table.
 * Mirrors fo-mobile features/notifications/constants.ts NOTIFICATION_TARGET_HREF and app/+native-intent.tsx;
 * the paths must stay in step with `routes nav` in app.contract (routing.test.ts checks).
 */
export type Destination =
  | { kind: 'chat'; botId: string; at: string }
  | { kind: 'home' }
  | { kind: 'invite'; code: string }
  | { kind: 'posting'; id: string }
  | { kind: 'none' }

export type Target = { kind: string; id: string; messageId?: string }

export const BOT_HOME_PATH = '/'
export const CHAT_PATH = (botId: string) => `/bots/${botId}`
export const INVITE_PATH = (code: string) => `/invite/${code}`

const CHAT_LINK = /^(?:pushbot:\/\/|\/)bots\/([^/?#]+)\/?(?:\?(.*))?$/
const HOME_LINK = /^(?:pushbot:\/\/\/?|\/)$/

const chat = (botId: string, at = ''): Destination => ({ kind: 'chat', botId, at })

/** A notification row or a push payload target. fo-mobile's bot, conversation and posting kinds; the rest stay put. */
export const targetDestination = ({ kind, id, messageId }: Target): Destination => {
  if (kind === 'bot' && id) return chat(id, messageId ?? '')
  if (kind === 'conversation') return { kind: 'home' }
  if (kind === 'posting' && id) return { kind: 'posting', id }
  return { kind: 'none' }
}

export const notificationDestination = ({ target }: Pick<AppNotification, 'target'>): Destination => targetDestination(target)

/** The data a push carries (APNs custom keys): the same {kind, id, messageId?} as a notification target. */
export const pushDestination = (data: unknown): Destination => {
  if (!data || typeof data !== 'object') return { kind: 'none' }
  const { kind, id, messageId } = data as Record<string, unknown>
  if (typeof kind !== 'string' || typeof id !== 'string') return { kind: 'none' }
  return targetDestination({ kind, id, messageId: typeof messageId === 'string' ? messageId : undefined })
}

/** A launch or running-app link: pushbot://bots/<id>[?at=], pushbot://invite/<code>, or the path the router hands over. */
export const linkDestination = (link: string): Destination => {
  const text = link.trim()
  const code = text.includes('invite') ? inviteCodeOf(text) : null
  if (code !== null) return { kind: 'invite', code }
  const m = CHAT_LINK.exec(text)
  if (m) return chat(decodeURIComponent(m[1] ?? ''), new URLSearchParams(m[2] ?? '').get('at') ?? '')
  return HOME_LINK.test(text) ? { kind: 'home' } : { kind: 'none' }
}

/** The in-app path a destination opens; '' when it leaves the app or goes nowhere. */
export const pathOf = (d: Destination): string => {
  switch (d.kind) {
    case 'chat':
      return d.at ? `${CHAT_PATH(d.botId)}?at=${encodeURIComponent(d.at)}` : CHAT_PATH(d.botId)
    case 'home':
      return BOT_HOME_PATH
    case 'invite':
      return INVITE_PATH(d.code)
    default:
      return ''
  }
}
