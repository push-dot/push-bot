import { DomainError } from '../../domain/errors'
import { type SessionGrant, sessionFromGrant } from '../../domain/session'
import type { SessionStore } from './session-store'

export type RefresherDeps = {
  sessions: SessionStore
  exchange: (refreshToken: string) => Promise<SessionGrant>
  now: () => number
}

export type Refresh = (sentToken: string | undefined) => Promise<boolean>

/** `freeze` starts no new exchange for this sign-in, then resolves once the one in flight has saved or dropped its tokens, or after `timeoutMs`. */
export type Refresher = Refresh & { freeze: (timeoutMs?: number) => Promise<void> }

/** How long a sign-out waits for a refresh in flight before it goes on with the token it has. */
export const SETTLE_TIMEOUT_MS = 5_000

const isSessionRefusal = (error: unknown) => error instanceof DomainError && (error.failure.kind === 'unauthorized' || error.failure.kind === 'invalid')

/** What one sign-in owns. A sign-in or sign-out starts a new one; the old one's answers and retries are ignored. */
type Generation = {
  /** Access tokens this sign-in has rotated away from: a request sent with one may retry on the session it made. */
  rotated: Set<string>
  inFlight: Promise<boolean> | null
  /** A sign-out is under way: no new exchange, so the refresh token it reads is the last one. */
  frozen: boolean
}

const newGeneration = (): Generation => ({ rotated: new Set(), inFlight: null, frozen: false })

export const createRefresher = ({ sessions, exchange, now }: RefresherDeps): Refresher => {
  let generation = newGeneration()
  sessions.onSignInOrOut(() => {
    generation = newGeneration()
  })

  const run = async (own: Generation, refreshToken: string, accessToken: string) => {
    // Still this sign-in, and nothing else saved a session while the exchange was out: only then may its answer land.
    const stillCurrent = () => generation === own && sessions.load()?.refreshToken === refreshToken
    try {
      const grant = await exchange(refreshToken)
      if (!stillCurrent()) return false
      sessions.save(sessionFromGrant(grant, now()))
      own.rotated.add(accessToken)
      return true
    } catch (error) {
      if (isSessionRefusal(error) && stillCurrent()) sessions.clear()
      return false
    }
  }

  const refresh: Refresh = (sentToken) => {
    const own = generation
    const current = sessions.load()
    if (current === null || sentToken === undefined) return Promise.resolve(false)
    // A token from another sign-in, or never issued to this one, is not this session's request: never retry it.
    if (current.accessToken !== sentToken) return Promise.resolve(own.rotated.has(sentToken))
    if (own.inFlight === null && own.frozen) return Promise.resolve(false)
    own.inFlight ??= run(own, current.refreshToken, current.accessToken).finally(() => {
      own.inFlight = null
    })
    return own.inFlight
  }

  const freeze = async (timeoutMs = SETTLE_TIMEOUT_MS) => {
    const own = generation
    own.frozen = true
    let timer: ReturnType<typeof setTimeout> | undefined
    const timeout = new Promise<void>((resolve) => {
      timer = setTimeout(resolve, timeoutMs)
    })
    const drained = (async () => {
      while (own.inFlight) await own.inFlight
    })()
    await Promise.race([drained, timeout])
    clearTimeout(timer)
  }

  return Object.assign(refresh, { freeze })
}
