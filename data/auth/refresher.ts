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
    // A sign-out or another sign-in while the exchange was out wins: its answer must not bring the old session back.
    const stillCurrent = () => sessions.load()?.refreshToken === current.refreshToken
    try {
      const grant = await exchange(current.refreshToken)
      if (!stillCurrent()) return sessions.load() !== null
      sessions.save(sessionFromGrant(grant, now()))
      return true
    } catch (error) {
      if (isSessionRefusal(error) && stillCurrent()) sessions.clear()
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
