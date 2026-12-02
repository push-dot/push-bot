import { DomainError, malformedFailure } from '../../domain/errors'

export type DataEnvelope<T> = { data: T }

export const unwrap = <T>(body: unknown, status: number): T => {
  if (typeof body !== 'object' || body === null || !('data' in body)) throw new DomainError(malformedFailure(status))
  return (body as DataEnvelope<T>).data
}
