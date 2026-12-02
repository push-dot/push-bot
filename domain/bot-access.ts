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
