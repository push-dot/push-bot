import { STREAM_ERROR } from './constants'
import type { StreamEvent, StreamEventType } from './types'

type FieldKind = 'string' | 'number' | 'boolean' | 'object' | 'array' | 'date' | readonly string[]
type Fields = Record<string, FieldKind>

const STAMP: Fields = { seq: 'number', at: 'date', turn: 'string' }

const TOOL_STATES = ['run', 'ok', 'err', 'wait'] as const
const STATUS_PHASES = ['queued', 'thinking', 'working', 'waiting'] as const
const AWAITING = ['approval', 'choice'] as const

const FIELDS: Record<StreamEventType, Fields> = {
  token: { text: 'string' },
  status: { text: 'string', phase: STATUS_PHASES, since: 'date' },
  tool: { name: 'string', state: TOOL_STATES, summary: 'string' },
  a2ui: { kind: 'string', surfaceId: 'string', messages: 'array' },
  think: { seconds: 'number' },
  file: { name: 'string', fileId: 'string', downloadUrl: 'string' },
  notice: { text: 'string' },
  cancelled: {},
  done: {},
  error: { error: 'object' },
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

const isKind = (value: unknown, kind: FieldKind) => {
  if (typeof kind !== 'string') return typeof value === 'string' && kind.includes(value)
  if (kind === 'array') return Array.isArray(value)
  if (kind === 'object') return isRecord(value)
  if (kind === 'date') return typeof value === 'string' && !Number.isNaN(Date.parse(value))
  return typeof value === kind
}

const hasFields = (value: Record<string, unknown>, fields: Fields) => Object.entries(fields).every(([key, kind]) => isKind(value[key], kind))

const isEventType = (type: unknown): type is StreamEventType => typeof type === 'string' && Object.keys(FIELDS).includes(type)

const parseError = (): StreamEvent => ({ type: 'error', error: { code: STREAM_ERROR.parse, message: 'malformed stream frame' } })

const isValid = (value: Record<string, unknown>, type: StreamEventType) => {
  if (!hasFields(value, FIELDS[type])) return false
  if (type === 'error') return isRecord(value.error) && typeof value.error.code === 'string'
  if (!hasFields(value, STAMP)) return false
  if (type === 'done') return value.awaiting === undefined || isKind(value.awaiting, AWAITING)
  if (type === 'status' && value.phase === 'queued') return typeof value.ahead === 'number'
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
