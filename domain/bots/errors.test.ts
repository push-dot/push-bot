import { describe, expect, test } from 'bun:test'
import { DomainError, failureFrom, networkFailure } from '../errors'
import { botErrorCopy, botErrorKind, replyOf } from './errors'

const failure = (status: number, code: string, details?: unknown) => new DomainError(failureFrom(status, { error: { code, message: 'x', details } }))

describe('bot errors', () => {
  test('codes map to kinds', () => {
    expect(botErrorKind(failure(403, 'BOT_LIMIT'))).toBe('limit')
    expect(botErrorKind(failure(409, 'REVISION_CONFLICT'))).toBe('conflict')
    expect(botErrorKind(failure(403, 'DEFAULT_BOT_PROTECTED'))).toBe('protected')
    expect(botErrorKind(new Error('x'))).toBe('other')
  })
  test('a limit error names the plan and count when the server sends them', () => {
    expect(botErrorCopy(failure(403, 'BOT_LIMIT', { plan: 'FREE', limit: 3 })).body).toBe('FREE에서는 회사 Bot을 3개까지 만들 수 있어요.')
    expect(botErrorCopy(failure(403, 'BOT_LIMIT')).body).toBe('플랜에서 만들 수 있는 회사 Bot 수에 도달했어요.')
  })
  test('a refusal and a dropped connection both become a reply', () => {
    expect(replyOf(failure(409, 'REVISION_CONFLICT'))).toEqual({
      ok: false,
      code: 'REVISION_CONFLICT',
      title: '다시 열어 주세요',
      body: '다른 곳에서 먼저 바뀌었어요.',
    })
    // fo-mobile bot-errors has no kind for a dropped connection or a missing consent: both read as the plain failure.
    const plain = { ok: false, title: '처리하지 못했어요', body: '잠시 뒤에 다시 해 주세요.' }
    expect(replyOf(new DomainError(networkFailure('offline')))).toEqual({ ...plain, code: 'NETWORK_ERROR' })
    expect(replyOf(failure(403, 'CONSENT_REQUIRED'))).toEqual({ ...plain, code: 'CONSENT_REQUIRED' })
  })
})
