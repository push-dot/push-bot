import { INVALID_RESPONSE } from './constants'

export type ErrorKind = 'unauthorized' | 'forbidden' | 'notFound' | 'conflict' | 'invalid' | 'rateLimited' | 'server' | 'network' | 'unknown'

export type ApiFailure = {
  kind: ErrorKind
  status: number
  code: string
  message: string
  details: Record<string, unknown> | null
}

export class DomainError extends Error {
  readonly failure: ApiFailure

  constructor(failure: ApiFailure) {
    super(failure.message)
    this.name = 'DomainError'
    this.failure = failure
  }
}

const KIND_BY_STATUS: Record<number, ErrorKind> = {
  0: 'network',
  400: 'invalid',
  401: 'unauthorized',
  403: 'forbidden',
  404: 'notFound',
  409: 'conflict',
  422: 'invalid',
  429: 'rateLimited',
}

export const kindOfStatus = (status: number): ErrorKind => KIND_BY_STATUS[status] ?? (status >= 500 ? 'server' : 'unknown')

type ErrorBody = { code?: unknown; message?: unknown; details?: unknown }

const readBody = (body: unknown): ErrorBody => {
  if (typeof body !== 'object' || body === null) return {}
  const envelope = body as { error?: unknown }
  return typeof envelope.error === 'object' && envelope.error !== null ? (envelope.error as ErrorBody) : {}
}

export const failureFrom = (status: number, body: unknown, fallbackMessage = 'request failed'): ApiFailure => {
  const { code, message, details } = readBody(body)
  return {
    kind: kindOfStatus(status),
    status,
    code: typeof code === 'string' ? code : status === 0 ? 'NETWORK_ERROR' : 'HTTP_ERROR',
    message: typeof message === 'string' ? message : fallbackMessage,
    details: typeof details === 'object' && details !== null ? (details as Record<string, unknown>) : null,
  }
}

export const networkFailure = (message: string): ApiFailure => failureFrom(0, null, message)

export const malformedFailure = (status: number): ApiFailure => ({
  kind: 'server',
  status,
  code: INVALID_RESPONSE,
  message: 'malformed response body',
  details: null,
})
