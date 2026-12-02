import { REFRESH_LEEWAY_MS } from './constants'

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

export const parseSession = (raw: string | null | undefined): Session | null => {
  if (!raw) return null
  try {
    const value: unknown = JSON.parse(raw)
    if (typeof value !== 'object' || value === null) return null
    const { accessToken, refreshToken, accessExpiresAt } = value as Record<string, unknown>
    if (!isString(accessToken) || !isString(refreshToken) || typeof accessExpiresAt !== 'number') return null
    return { accessToken, refreshToken, accessExpiresAt }
  } catch {
    return null
  }
}
