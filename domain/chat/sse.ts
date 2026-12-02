import { SSE_DATA_PREFIX, SSE_LINE_BREAK, STREAM_ERROR } from './constants'
import type { StreamEvent, StreamEventType } from './types'

type FieldKind = 'string' | 'number' | 'boolean' | 'object' | 'array'
type Fields = Record<string, FieldKind>

const STAMP: Fields = { seq: 'number', at: 'string', turn: 'string' }

const FIELDS: Record<StreamEventType, Fields> = {
  token: { text: 'string' },
  status: { text: 'string', phase: 'string', since: 'string' },
  tool: { name: 'string', state: 'string', summary: 'string' },
  a2ui: { kind: 'string', surfaceId: 'string', messages: 'array' },
  think: { seconds: 'number' },
  file: { name: 'string', fileId: 'string', downloadUrl: 'string' },
  notice: { text: 'string' },
  cancelled: {},
  done: {},
  error: { error: 'object' },
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

const isKind = (value: unknown, kind: FieldKind) => (kind === 'array' ? Array.isArray(value) : kind === 'object' ? isRecord(value) : typeof value === kind)

const hasFields = (value: Record<string, unknown>, fields: Fields) => Object.entries(fields).every(([key, kind]) => isKind(value[key], kind))

const isEventType = (type: unknown): type is StreamEventType => typeof type === 'string' && Object.keys(FIELDS).includes(type)

const parseError = (): StreamEvent => ({ type: 'error', error: { code: STREAM_ERROR.parse, message: 'malformed stream frame' } })

const isValid = (value: Record<string, unknown>, type: StreamEventType) => {
  if (!hasFields(value, FIELDS[type])) return false
  if (type === 'error') return isRecord(value.error) && typeof value.error.code === 'string'
  if (!hasFields(value, STAMP)) return false
  return type !== 'status' || value.phase !== 'waiting' || typeof value.cardId === 'string'
}

export const parseData = (data: string): StreamEvent | null => {
  let value: unknown
  try {
    value = JSON.parse(data)
  } catch {
    return parseError()
  }
  if (!isRecord(value)) return parseError()
  if (!isEventType(value.type)) return typeof value.type === 'string' ? null : parseError()
  return isValid(value, value.type) ? (value as StreamEvent) : parseError()
}

export const parseLine = (line: string): StreamEvent | null =>
  line.startsWith(SSE_DATA_PREFIX) ? parseData(line.slice(SSE_DATA_PREFIX.length).trimStart()) : null

export const parseFrame = (frame: string): StreamEvent[] =>
  frame.split(SSE_LINE_BREAK).flatMap((line) => parseLine(line) ?? [])
