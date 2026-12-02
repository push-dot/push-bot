import type { ApiFailure } from '../errors'
import { A2UI_FAILURE_COPY, A2UI_NOT_ANSWERABLE } from './constants'

/** card: ask the server to reopen the expired card (다시 요청). answer: send the same answer again. none: nothing more to do. */
export type A2uiRetry = 'card' | 'answer' | 'none'

export type A2uiReply = { ok: boolean; resumed: boolean; code: string; message: string; retry: A2uiRetry }

export const A2UI_OK = (resumed: boolean): A2uiReply => ({ ok: true, resumed, code: '', message: '', retry: 'none' })

const BY_CODE: Readonly<Record<string, { message: string; retry: A2uiRetry }>> = {
  APPROVAL_EXPIRED: { message: A2UI_FAILURE_COPY.expired, retry: 'card' },
  APPROVAL_ALREADY_RESOLVED: { message: A2UI_FAILURE_COPY.resolved, retry: 'none' },
  APPROVAL_SUPERSEDED: { message: A2UI_FAILURE_COPY.superseded, retry: 'none' },
  [A2UI_NOT_ANSWERABLE]: { message: A2UI_FAILURE_COPY.failed, retry: 'none' },
}

/** What the card says and offers when the server refused an answer or a 다시 요청. Anything unknown can be sent again. */
export const a2uiFailure = (failure: Pick<ApiFailure, 'code'>): A2uiReply => {
  const known = BY_CODE[failure.code] ?? { message: A2UI_FAILURE_COPY.failed, retry: 'answer' }
  return { ok: false, resumed: false, code: failure.code, ...known }
}
