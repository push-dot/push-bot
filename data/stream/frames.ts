import { STREAM_PARSE_ERROR } from '../../domain/constants'

export type ParseFailure = { type: 'error'; error: { code: string; message: string } }

export const parseFrame = <F>(data: string | ArrayBuffer | undefined): F | ParseFailure => {
  const text = typeof data === 'string' ? data : data === undefined ? '' : new TextDecoder().decode(data)
  try {
    const value: unknown = JSON.parse(text)
    if (typeof value === 'object' && value !== null && typeof (value as { type?: unknown }).type === 'string') return value as F
  } catch {}
  return { type: 'error', error: { code: STREAM_PARSE_ERROR, message: 'malformed stream frame' } }
}
