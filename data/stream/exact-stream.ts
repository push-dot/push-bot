import { HTTP_NO_CONTENT, HTTP_UNAUTHORIZED } from '../../domain/constants'

export type ExactStreamEvent = {
  type: string
  data?: string | ArrayBuffer
  kind?: string
  message?: string
  status?: number
}

export type StreamClose = { kind: 'ended' } | { kind: 'idle' } | { kind: 'unauthorized' } | { kind: 'rejected'; error: { code: string; message: string } }

export type StreamSignal = { type: 'open' } | { type: 'data'; data: string } | { type: 'close'; reason: StreamClose }

const closeOf = ({ kind, status, message = '' }: ExactStreamEvent): StreamClose => {
  if (kind === 'Response' && status === HTTP_NO_CONTENT) return { kind: 'idle' }
  if (kind === 'Response' && status === HTTP_UNAUTHORIZED) return { kind: 'unauthorized' }
  if (kind === 'Response') return { kind: 'rejected', error: { code: `HTTP_${status}`, message } }
  if (kind === 'Refused') return { kind: 'rejected', error: { code: 'REFUSED', message } }
  return { kind: 'ended' }
}

export const signalOf = (event: ExactStreamEvent): StreamSignal => {
  if (event.type === 'open') return { type: 'open' }
  if (event.type === 'error') return { type: 'close', reason: closeOf(event) }
  return { type: 'data', data: typeof event.data === 'string' ? event.data : new TextDecoder().decode(event.data ?? new ArrayBuffer(0)) }
}
