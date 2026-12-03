import { DomainError } from '../../domain/errors'
import { type SessionGrant, sessionFromGrant } from '../../domain/session'
import type { SessionStore } from './session-store'

export type RefresherDeps = {
  sessions: SessionStore
  exchange: (refreshToken: string) => Promise<SessionGrant>
  now: () => number
}

export type Refresh = (sentToken: string | undefined) => Promise<boolean>

/** `settled` resolves once the exchange in flight, if any, has saved or dropped its tokens. */
export type Refresher = Refresh & { settled: () => Promise<unknown> }

const isSessionRefusal = (error: unknown) => error instanceof DomainError && (error.failure.kind === 'unauthorized' || error.failure.kind === 'invalid')

export const createRefresher = ({ sessions, exchange, now }: RefresherDeps): Refresher => {
  let inFlight: Promise<boolean> | null = null
  // Access tokens this refresher rotated away from: only a request sent with one of them may retry on the session it made.
  const rotated = new Set<string>()

  const run = async (sentToken: string | undefined) => {
    const current = sessions.load()
    if (current === null) return false
    if (current.accessToken !== sentToken) return sentToken !== undefined && rotated.has(sentToken)
    // A sign-out or another sign-in while the exchange was out wins: its answer must not bring the old session back.
    const stillCurrent = () => sessions.load()?.refreshToken === current.refreshToken
    try {
      const grant = await exchange(current.refreshToken)
      // Another account is signed in now, or none: the request was sent as the old one and must not retry as the new.
      if (!stillCurrent()) return false
      sessions.save(sessionFromGrant(grant, now()))
      rotated.add(current.accessToken)
      return true
    } catch (error) {
      if (isSessionRefusal(error) && stillCurrent()) sessions.clear()
      return false
    }
  }

  const refresh: Refresh = (sentToken) => {
    inFlight ??= run(sentToken).finally(() => {
      inFlight = null
    })
    return inFlight
  }
  return Object.assign(refresh, { settled: () => inFlight ?? Promise.resolve() })
}
