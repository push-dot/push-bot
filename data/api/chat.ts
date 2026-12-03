import { type ApiClient, CLIENT_APP, IDEMPOTENCY_KEY, type Query } from './client'
import type { A2uiVersion } from './contract/a2ui'
import type { BotDetail, CancelResult, SendBody, Transcript, TranscriptMatches } from './contract/bot-contract'

export const TRANSCRIPT_PAGE_SIZE = 30

// fo-mobile a2ui-version.ts: iOS draws A2UI 1.0, sent on every request that returns Bot frames (the server's default is v0.9.1).
export const A2UI_VERSION: A2uiVersion = '1.0'
const FRAMES = { 'A2UI-Version': A2UI_VERSION }

export type StreamRequest = { url: string; init: RequestInit }

const botPath = (botId: string, rest: string) => `bots/${encodeURIComponent(botId)}/${rest}`

// GET bots/:id/transcript: newest turn first, `live` on the first page while a run is under way. Not enveloped.
export const fetchTranscript = (api: ApiClient, botId: string, cursor: string | null) =>
  api.envelope<Transcript>('GET', botPath(botId, 'transcript'), { query: { limit: TRANSCRIPT_PAGE_SIZE, cursor }, headers: FRAMES })

export const findInChat = (api: ApiClient, botId: string, q: string) => api.get<TranscriptMatches>(botPath(botId, 'transcript/matches'), { query: { q } })

export const clearChat = (api: ApiClient, botId: string) => api.delete(botPath(botId, 'transcript'))

export const cancelRun = (api: ApiClient, botId: string) => api.post<CancelResult>(botPath(botId, 'stream/cancel'))

const streamHeaders = (token: string | null, send: { key: string | null } | null): Record<string, string> => ({
  Accept: 'text/event-stream',
  'X-Client-App': CLIENT_APP,
  ...FRAMES,
  // The server does not require a key on `.../stream`, but enqueues one job per key: only a transport resend of this very
  // request is deduplicated. The app makes a new key per send, so sending again starts a new run.
  // A body is JSON whether or not it carries a key; the key is its own header.
  ...(send ? { 'Content-Type': 'application/json' } : {}),
  ...(send?.key ? { [IDEMPOTENCY_KEY]: send.key } : {}),
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
})

// The stream's fetch happens in the answer with `exactStream`, where the client's retry cannot run: the caller
// renews the token first (freshToken, or renewToken after a 401).
// `key` is the send's own: a resend after a 401 passes the first try's key, so the server enqueues one job.
export const sendRequest = (api: ApiClient, botId: string, body: SendBody, token: string | null, key: string): StreamRequest => ({
  url: api.urlOf(botPath(botId, 'messages/stream')),
  init: { method: 'POST', headers: streamHeaders(token, { key }), body: JSON.stringify(body) },
})

export const followRequest = (api: ApiClient, botId: string, after: number | null, token: string | null): StreamRequest => {
  const query: Query = { after }
  return { url: api.urlOf(botPath(botId, 'stream'), query), init: { method: 'GET', headers: streamHeaders(token, null) } }
}

export const fetchBot = (api: ApiClient, botId: string) => api.get<BotDetail>(`bots/${encodeURIComponent(botId)}`)

// fo-mobile convertDocumentProfile: a card's 지원용 프로필로 makes the application profile at once and answers its document.
export const convertToProfile = (api: ApiClient, documentId: string) =>
  api.post<{ documentId: string; jobId?: string }>(`documents/${encodeURIComponent(documentId)}/profile`, { body: {} })
