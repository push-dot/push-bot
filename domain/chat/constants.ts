import type { UploadFailure } from '../files'

export const RESUME_DELAYS_MS = [1_000, 2_000, 4_000] as const

export const REFRESH_RESUME_DELAY_MS = 0

export const MS_PER_SECOND = 1_000

export const STREAM_ERROR = {
  parse: 'STREAM_PARSE',
  lost: 'STREAM_LOST',
  unauthorized: 'UNAUTHORIZED',
} as const

// A picked file that did not go up before its message (fo-mobile UPLOAD_ERROR_CODE and its words, domain/files).
export const UPLOAD_ERROR = {
  failed: 'UPLOAD_FAILED',
  rejected: 'UPLOAD_REJECTED',
  tooBig: 'UPLOAD_TOO_LARGE',
  quota: 'UPLOAD_QUOTA',
} as const satisfies Record<UploadFailure, string>
