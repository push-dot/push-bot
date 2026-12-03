import { DomainError } from '../errors'
import { BOT_ERROR_COPY as E } from './copy'

export type BotErrorKind = 'limit' | 'protected' | 'conflict' | 'consent' | 'network' | 'other'
export type BotErrorCopy = { title: string; body: string }

const KIND_OF_CODE: Record<string, BotErrorKind> = {
  BOT_LIMIT: 'limit',
  DEFAULT_BOT_PROTECTED: 'protected',
  REVISION_CONFLICT: 'conflict',
  CONSENT_REQUIRED: 'consent',
}

export const botErrorKind = (error: unknown): BotErrorKind => {
  if (!(error instanceof DomainError)) return 'other'
  return error.failure.kind === 'network' ? 'network' : (KIND_OF_CODE[error.failure.code] ?? 'other')
}

const limitCopy = (error: unknown): BotErrorCopy => {
  const details = error instanceof DomainError ? error.failure.details : null
  const limit = Number(details?.limit)
  const plan = details?.plan != null ? String(details.plan) : ''
  if (Number.isInteger(limit) && plan) return { title: E.limitTitle, body: `${plan}${E.limitBodyMid}${limit}${E.limitBodyTail}` }
  return { title: E.limitTitle, body: E.limitBody }
}

export const botErrorCopy = (error: unknown): BotErrorCopy => {
  const kind = botErrorKind(error)
  return kind === 'limit' ? limitCopy(error) : kind === 'other' ? E.fallback : E[kind]
}

/** The reply a write gives the Contract: a refusal or a dropped connection is data the view toasts. */
export type Reply = { ok: boolean; code: string; title: string; body: string }

export const okReply: Reply = { ok: true, code: '', title: '', body: '' }

export const replyOf = (error: unknown): Reply => {
  const copy = botErrorCopy(error)
  return { ok: false, code: error instanceof DomainError ? error.failure.code : 'UNKNOWN', ...copy }
}
