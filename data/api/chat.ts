import { type ApiClient, CLIENT_APP, type Query } from './client'
import type { BotDetail, CancelResult, SendBody, Transcript, TranscriptMatches } from './contract/bot-contract'

export const TRANSCRIPT_PAGE_SIZE = 30

export type StreamRequest = { url: string; init: RequestInit }

const botPath = (botId: string, rest: string) => `bots/${encodeURIComponent(botId)}/${rest}`

// GET bots/:id/transcript: newest turn first, `live` on the first page while a run is under way. Not enveloped.
export const fetchTranscript = (api: ApiClient, botId: string, cursor: string | null) =>
  api.envelope<Transcript>('GET', botPath(botId, 'transcript'), { query: { limit: TRANSCRIPT_PAGE_SIZE, cursor } })

export const findInChat = (api: ApiClient, botId: string, q: string) => api.get<TranscriptMatches>(botPath(botId, 'transcript/matches'), { query: { q } })

export const clearChat = (api: ApiClient, botId: string) => api.delete(botPath(botId, 'transcript'))

export const cancelRun = (api: ApiClient, botId: string) => api.post<CancelResult>(botPath(botId, 'stream/cancel'))

const streamHeaders = (token: string | null, json: boolean): Record<string, string> => ({
  Accept: 'text/event-stream',
  'X-Client-App': CLIENT_APP,
  ...(json ? { 'Content-Type': 'application/json' } : {}),
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
})

// The stream's fetch happens in the answer with `exactStream`, where the client's retry cannot run: the caller
// renews the token first (freshToken, or renewToken after a 401).
export const sendRequest = (api: ApiClient, botId: string, body: SendBody, token: string | null): StreamRequest => ({
  url: api.urlOf(botPath(botId, 'messages/stream')),
  init: { method: 'POST', headers: streamHeaders(token, true), body: JSON.stringify(body) },
})

export const followRequest = (api: ApiClient, botId: string, after: number | null, token: string | null): StreamRequest => {
  const query: Query = { after }
  return { url: api.urlOf(botPath(botId, 'stream'), query), init: { method: 'GET', headers: streamHeaders(token, false) } }
}

export const fetchBot = (api: ApiClient, botId: string) => api.get<BotDetail>(`bots/${encodeURIComponent(botId)}`)

// fo-mobile convertDocumentProfile: a card's 지원용 프로필로 makes the application profile at once and answers its document.
export const convertToProfile = (api: ApiClient, documentId: string) =>
  api.post<{ documentId: string; jobId?: string }>(`documents/${encodeURIComponent(documentId)}/profile`, { body: {} })
