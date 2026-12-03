import type { ApiFailure } from './errors'

const COOLDOWN_FALLBACK_SEC = 168

export type PhoneAuthFailure =
  | { kind: 'invalid' | 'expired' | 'too-many' | 'taken' | 'unavailable' | 'pending-expired' | 'unknown' }
  | { kind: 'cooldown'; retryAfterSec: number }

export const mapPhoneAuthError = (failure: ApiFailure): PhoneAuthFailure => {
  switch (failure.code) {
    case 'PHONE_CODE_INVALID':
      return { kind: 'invalid' }
    case 'PHONE_CODE_EXPIRED':
      return { kind: 'expired' }
    case 'PHONE_TAKEN':
      return { kind: 'taken' }
    case 'NOT_CONFIGURED':
      return { kind: 'unavailable' }
    case 'TOKEN_EXPIRED':
    case 'UNAUTHENTICATED':
      return { kind: 'pending-expired' }
    case 'RATE_LIMITED': {
      if (failure.message === 'too many attempts') return { kind: 'too-many' }
      const retryAfterSec = Number(failure.details?.retryAfterSec)
      return { kind: 'cooldown', retryAfterSec: Number.isFinite(retryAfterSec) && retryAfterSec > 0 ? retryAfterSec : COOLDOWN_FALLBACK_SEC }
    }
    default:
      return { kind: 'unknown' }
  }
}

export const OTP_INVALID = '인증번호가 맞지 않아요. 다시 확인해 주세요.'
export const OTP_EXPIRED = '인증번호가 만료됐어요. 새 번호를 받아 주세요.'
export const PHONE_UNAVAILABLE = '지금은 인증번호를 보낼 수 없어요. 잠시 후 다시 시도해 주세요.'
export const PHONE_TAKEN = '이 번호로 로그인할 수 없어요. 다른 번호로 시도해 주세요.'
export const PENDING_EXPIRED = '로그인 시간이 지났어요. 다시 로그인해 주세요.'
export const TRY_AGAIN = '잠시 후 다시 시도해 주세요.'

export const phoneFailureLine = (failure: PhoneAuthFailure) => {
  switch (failure.kind) {
    case 'invalid':
      return OTP_INVALID
    case 'expired':
      return OTP_EXPIRED
    case 'unavailable':
      return PHONE_UNAVAILABLE
    case 'taken':
      return PHONE_TAKEN
    case 'pending-expired':
      return PENDING_EXPIRED
    default:
      return TRY_AGAIN
  }
}
