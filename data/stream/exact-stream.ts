import type { CloseReason, ServerError } from '../../domain/chat'
import { HTTP_NO_CONTENT, HTTP_UNAUTHORIZED } from '../../domain/constants'

export type ExactStreamEvent = {
  type: string
  data?: string | ArrayBuffer
  kind?: string
  message?: string
  status?: number
  /** A refused reply's `Headers`; a record when the host hands over a plain object. */
  headers?: { get?: (name: string) => string | null } | Record<string, string>
}

export type StreamClose = CloseReason

export type StreamSignal = { type: 'open' } | { type: 'data'; data: string } | { type: 'close'; reason: StreamClose }

// A refused request's reply (its body is the event's `data`) is push-be's `{error: {code, message, details}}`; its code (CONSENT_REQUIRED, QUEUE_BUSY)
// says what to do, and `Retry-After` stands in for a missing `details.retryAfterSec` (fo-mobile client.ts queueBusy).
const retryAfterOf = (headers: ExactStreamEvent['headers']) => {
  if (!headers) return 0
  if (typeof headers.get === 'function') return Number(headers.get('Retry-After'))
  const entry = Object.entries(headers).find(([name]) => name.toLowerCase() === 'retry-after')
  return Number(entry?.[1])
}

const bodyOf = ({ data }: ExactStreamEvent) => (typeof data === 'string' ? data : new TextDecoder().decode(data ?? new ArrayBuffer(0)))

const replyError = (event: ExactStreamEvent): ServerError | null => {
  try {
    const body: unknown = JSON.parse(bodyOf(event))
    const error = typeof body === 'object' && body !== null && 'error' in body ? body.error : null
    if (typeof error !== 'object' || error === null || !('code' in error) || typeof error.code !== 'string') return null
    const details = 'details' in error && typeof error.details === 'object' && error.details !== null ? error.details : {}
    const retry = retryAfterOf(event.headers)
    return {
      code: error.code,
      message: 'message' in error && typeof error.message === 'string' ? error.message : '',
      details: 'retryAfterSec' in details || !(retry > 0) ? details : { ...details, retryAfterSec: retry },
    }
  } catch {
    return null
  }
}

const closeOf = (event: ExactStreamEvent): StreamClose => {
  const { kind, status, message = '' } = event
  if (kind === 'Response' && status === HTTP_NO_CONTENT) return { kind: 'idle' }
  if (kind === 'Response' && status === HTTP_UNAUTHORIZED) return { kind: 'unauthorized' }
  if (kind === 'Response') return { kind: 'rejected', error: replyError(event) ?? { code: `HTTP_${status}`, message } }
  if (kind === 'Refused') return { kind: 'rejected', error: { code: 'REFUSED', message } }
  return { kind: 'ended' }
}

export const signalOf = (event: ExactStreamEvent): StreamSignal => {
  if (event.type === 'open') return { type: 'open' }
  if (event.type === 'error') return { type: 'close', reason: closeOf(event) }
  return { type: 'data', data: typeof event.data === 'string' ? event.data : new TextDecoder().decode(event.data ?? new ArrayBuffer(0)) }
}
