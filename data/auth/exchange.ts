import { DomainError, failureFrom, malformedFailure, networkFailure } from '../../domain/errors'
import { parseGrant, type SessionGrant } from '../../domain/session'
import type { FetchLike } from '../api/client'

export const createExchange =
  (baseUrl: string, fetchFn: FetchLike) =>
  async (refreshToken: string): Promise<SessionGrant> => {
    let res: Response
    try {
      res = await fetchFn(`${baseUrl.replace(/\/+$/, '')}/auth/refresh`, {
        method: 'POST',
        headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
        body: JSON.stringify({ refreshToken }),
      })
    } catch (error) {
      throw new DomainError(networkFailure(error instanceof Error ? error.message : 'network error'))
    }
    const body: unknown = await res.json().catch(() => null)
    if (!res.ok) throw new DomainError(failureFrom(res.status, body, 'refresh failed'))
    const grant = parseGrant(typeof body === 'object' && body !== null ? (body as { data?: unknown }).data : null)
    if (grant === null) throw new DomainError(malformedFailure(res.status))
    return grant
  }
