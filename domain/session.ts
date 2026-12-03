import { REFRESH_LEEWAY_MS } from './constants'
import { DomainError, malformedFailure } from './errors'

export type Session = {
  accessToken: string
  refreshToken: string
  accessExpiresAt: number
}

export type SessionGrant = {
  accessToken: string
  refreshToken: string
  expiresIn: number
}

export const sessionFromGrant = (grant: SessionGrant, now: number): Session => ({
  accessToken: grant.accessToken,
  refreshToken: grant.refreshToken,
  accessExpiresAt: now + grant.expiresIn * 1_000,
})

export const isAccessExpiring = (session: Session, now: number) => session.accessExpiresAt - now <= REFRESH_LEEWAY_MS

const isString = (value: unknown): value is string => typeof value === 'string' && value.length > 0

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

export const parseGrant = (value: unknown): SessionGrant | null => {
  if (!isRecord(value)) return null
  const { accessToken, refreshToken, expiresIn } = value
  if (!isString(accessToken) || !isString(refreshToken) || typeof expiresIn !== 'number' || !Number.isFinite(expiresIn) || expiresIn <= 0) return null
  return { accessToken, refreshToken, expiresIn }
}

/** A sign-in reply as a session, or the malformed-reply error: a 200 without tokens must not read as signed in. */
export const sessionOf = (value: unknown, now: number): Session => {
  const grant = parseGrant(value)
  if (grant === null) throw new DomainError(malformedFailure(200))
  return sessionFromGrant(grant, now)
}

export const parseSession = (raw: string | null | undefined): Session | null => {
  if (!raw) return null
  try {
    const value: unknown = JSON.parse(raw)
    if (!isRecord(value)) return null
    const { accessToken, refreshToken, accessExpiresAt } = value
    if (!isString(accessToken) || !isString(refreshToken) || typeof accessExpiresAt !== 'number') return null
    return { accessToken, refreshToken, accessExpiresAt }
  } catch {
    return null
  }
}
