export type BotAccessStatus = 'NONE' | 'WAITLISTED' | 'ADMITTED'

// GET/POST me/bot-access (push-be #490).
export type BotAccess = {
  status: BotAccessStatus
  source: 'OPEN' | 'INVITE' | 'STAFF' | null
  invitesLeft: number
  phoneVerified: boolean
  joinedAt: string | null
  admittedAt: string | null
}

// The link as shared (pushbot://invite/<code>) or as the router delivers it (/invite/<code>).
const INVITE_URL = /^(?:pushbot:\/\/invite|\/invite)\/([0-9a-z]{8})\/?$/i
const INVITE_CODE = /^[0-9a-z]{8}$/i

// Codes are 8-char Crockford base32, case-insensitive; the server compares upper-case.
export const inviteCodeOf = (link: string): string | null => {
  const text = link.trim()
  const code = INVITE_URL.exec(text)?.[1] ?? (INVITE_CODE.test(text) ? text : null)
  return code === null ? null : code.toUpperCase()
}
