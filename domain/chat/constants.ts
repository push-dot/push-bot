export const RESUME_DELAYS_MS = [1_000, 2_000, 4_000] as const

export const REFRESH_RESUME_DELAY_MS = 0

export const MS_PER_SECOND = 1_000

export const STREAM_ERROR = {
  parse: 'STREAM_PARSE',
  lost: 'STREAM_LOST',
  unauthorized: 'UNAUTHORIZED',
} as const

export const SSE_DATA_PREFIX = 'data:'

export const SSE_LINE_BREAK = /\r?\n/
