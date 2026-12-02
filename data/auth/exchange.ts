import { DomainError, failureFrom, networkFailure } from '../../domain/errors'
import type { SessionGrant } from '../../domain/session'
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
    return (body as { data: SessionGrant }).data
  }
