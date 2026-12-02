import { DomainError } from '../../domain/errors'
import { type SessionGrant, sessionFromGrant } from '../../domain/session'
import type { SessionStore } from './session-store'

export type RefresherDeps = {
  sessions: SessionStore
  exchange: (refreshToken: string) => Promise<SessionGrant>
  now: () => number
}

export type Refresh = (sentToken: string | undefined) => Promise<boolean>

const isSessionRefusal = (error: unknown) => error instanceof DomainError && (error.failure.kind === 'unauthorized' || error.failure.kind === 'invalid')

export const createRefresher = ({ sessions, exchange, now }: RefresherDeps): Refresh => {
  let inFlight: Promise<boolean> | null = null

  const run = async (sentToken: string | undefined) => {
    const current = sessions.load()
    if (current === null) return false
    if (current.accessToken !== sentToken) return true
    try {
      sessions.save(sessionFromGrant(await exchange(current.refreshToken), now()))
      return true
    } catch (error) {
      if (isSessionRefusal(error)) sessions.clear()
      return false
    }
  }

  return (sentToken) => {
    inFlight ??= run(sentToken).finally(() => {
      inFlight = null
    })
    return inFlight
  }
}
