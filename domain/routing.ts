import type { AppNotification } from '../data/api/wire'

/**
 * Every place a notification or a pushbot:// link can send the person, in one table.
 * Mirrors fo-mobile features/notifications/constants.ts NOTIFICATION_TARGET_HREF; the paths are the
 * ones `routes nav` in app.contract declares (app.test.contract opens each through the router).
 */
export type Destination =
  | { kind: 'chat'; botId: string; search: string }
  | { kind: 'home' }
  | { kind: 'invite'; code: string }
  | { kind: 'posting'; id: string }
  | { kind: 'none' }

export type Target = { kind: string; id: string }

const BOT_HOME_PATH = '/'
const CHAT_PATH = (botId: string) => `/bots/${botId}`
const INVITE_PATH = (code: string) => `/invite/${code}`
const NOTIFICATIONS_PATH = '/notifications'

// pushbot://<path> is the path the router delivers: `pushbot://bots/b1` and `/bots/b1` are one link.
const PATH_OF_LINK = /^pushbot:\/\/\/?/i
const CHAT_RULE = /^\/bots\/([^/?#]+)\/?(\?[^#]*)?$/
// Codes are 8-char Crockford base32, case-insensitive; the server compares upper-case.
const INVITE_RULE = /^\/invite\/([0-9a-z]{8})\/?$/i
// A push's tap opens push-be's data.navigate, the notification target as a path: /notification/<kind>/<id>.
const NOTIFICATION_RULE = /^\/notification\/([^/?#]+)\/([^/?#]*)\/?$/

/** A notification row's target. fo-mobile's bot, conversation and posting kinds; the rest stay put. */
export const targetDestination = ({ kind, id }: Target): Destination => {
  if (kind === 'bot' && id) return { kind: 'chat', botId: id, search: '' }
  if (kind === 'conversation') return { kind: 'home' }
  if (kind === 'posting' && id) return { kind: 'posting', id }
  return { kind: 'none' }
}

export const notificationDestination = ({ target }: Pick<AppNotification, 'target'>): Destination => targetDestination(target)

/** A launch or running-app link: pushbot://bots/<id>[?query], pushbot://invite/<code>, a push tap, or the path the router hands over. */
export const linkDestination = (link: string): Destination => {
  const path = link.trim().replace(PATH_OF_LINK, '/')
  const pushed = NOTIFICATION_RULE.exec(path)
  if (pushed?.[1]) {
    const dest = targetDestination({ kind: pushed[1], id: decodeURIComponent(pushed[2] ?? '') })
    // A tap always brings the app forward; a target with no screen here lands on Bot home.
    return dest.kind === 'none' ? { kind: 'home' } : dest
  }
  const invite = INVITE_RULE.exec(path)?.[1]
  if (invite) return { kind: 'invite', code: invite.toUpperCase() }
  const chat = CHAT_RULE.exec(path)
  if (chat?.[1]) return { kind: 'chat', botId: decodeURIComponent(chat[1]), search: chat[2] ?? '' }
  return path === BOT_HOME_PATH ? { kind: 'home' } : { kind: 'none' }
}

/** The in-app path a destination opens; '' when it leaves the app or goes nowhere. */
export const pathOf = (d: Destination): string => {
  switch (d.kind) {
    case 'chat':
      return `${CHAT_PATH(d.botId)}${d.search}`
    case 'home':
      return BOT_HOME_PATH
    case 'invite':
      return INVITE_PATH(d.code)
    default:
      return ''
  }
}

/** The path a link opens in the app. A posting has no screen here, so its push lands on the bell list that holds it. */
export const linkPath = (d: Destination, link: string): string => (d.kind === 'posting' ? NOTIFICATIONS_PATH : pathOf(d) || link)
