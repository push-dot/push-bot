import { HTTP_NO_CONTENT, HTTP_UNAUTHORIZED } from '../../domain/constants'
import { DomainError, failureFrom, malformedFailure, networkFailure } from '../../domain/errors'
import { isAccessExpiring } from '../../domain/session'
import type { Refresh } from '../auth/refresher'
import type { SessionStore } from '../auth/session-store'
import { unwrap } from './envelope'

// push-be gates /bots* for this app by this header (push-be #490); Push app requests omit it.
export const CLIENT_APP = 'push-bot'

// push-be core-api handler.ts `idempotent`: a signed-in POST other than `.../stream` without a UUID here is refused 400.
export const IDEMPOTENCY_KEY = 'Idempotency-Key'

export type FetchLike = (url: string, init: ExactInit) => Promise<Response>

export type Query = Record<string, string | number | boolean | null | undefined>

export type RequestOptions = {
  query?: Query
  body?: unknown
  headers?: Record<string, string>
  /** Raw bytes sent as they are (a multipart body), in place of a JSON `body`. */
  bytes?: Uint8Array
  /** Exact: send an app file as the body, streamed from disk. */
  exactBodyFrom?: string
  /** Exact: write a 2xx reply's body into this app file. */
  exactBodyTo?: string
}

// Exact's fetch fields beside RequestInit (reference.md, `fetch`).
export type ExactInit = RequestInit & { exactBodyFrom?: string; exactBodyTo?: string }

export type ExactResponse = Response & { exactBodyTo?: { path: string; bytes: number } | null }

export type ClientDeps = {
  baseUrl: string
  fetch: FetchLike
  sessions: SessionStore
  refresh: Refresh
  now: () => number
  /** A fresh UUID per write; the default is the runtime's. */
  uuid?: () => string
}

export type ApiClient = ReturnType<typeof createApiClient>

const searchOf = (query: Query = {}) => {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== '') params.set(key, String(value))
  }
  const text = params.toString()
  return text ? `?${text}` : ''
}

const readJson = async (res: Response): Promise<unknown> => {
  try {
    return await res.json()
  } catch {
    return null
  }
}

export const createApiClient = (deps: ClientDeps) => {
  const uuid = deps.uuid ?? (() => crypto.randomUUID())
  const base = deps.baseUrl.replace(/\/+$/, '')
  const urlOf = (path: string, query?: Query) => `${base}/${path.replace(/^\/+/, '')}${searchOf(query)}`

  const headersOf = (token: string | undefined, options: RequestOptions) => ({
    Accept: 'application/json',
    'X-Client-App': CLIENT_APP,
    ...(options.body === undefined ? {} : { 'Content-Type': 'application/json' }),
    ...(token ? { Authorization: `Bearer ${token}` } : {}),
    ...options.headers,
  })

  const send = async (method: string, path: string, options: RequestOptions, retried: boolean): Promise<Response> => {
    const token = deps.sessions.load()?.accessToken
    let res: Response
    try {
      res = await deps.fetch(urlOf(path, options.query), {
        method,
        headers: headersOf(token, options),
        body: (options.bytes as BodyInit | undefined) ?? (options.body === undefined ? undefined : JSON.stringify(options.body)),
        ...(options.exactBodyFrom ? { exactBodyFrom: options.exactBodyFrom } : {}),
        ...(options.exactBodyTo ? { exactBodyTo: options.exactBodyTo } : {}),
      })
    } catch (error) {
      throw new DomainError(networkFailure(error instanceof Error ? error.message : 'network error'))
    }
    if (res.status === HTTP_UNAUTHORIZED && token && !retried && (await deps.refresh(token))) {
      return send(method, path, options, true)
    }
    if (!res.ok) throw new DomainError(failureFrom(res.status, await readJson(res), res.statusText || 'request failed'))
    return res
  }

  // push-fe api-client `send`: one key per request, made before the first try, so the 401 retry resends the same key.
  const request = (method: string, path: string, options: RequestOptions) => {
    const keyed = method === 'POST' && !path.endsWith('/stream')
    return send(method, path, keyed ? { ...options, headers: { [IDEMPOTENCY_KEY]: uuid(), ...options.headers } } : options, false)
  }

  const body = async (method: string, path: string, options: RequestOptions) => {
    const res = await request(method, path, options)
    if (res.status === HTTP_NO_CONTENT) return { status: res.status, body: undefined }
    const json = await readJson(res)
    if (json === null) throw new DomainError(malformedFailure(res.status))
    return { status: res.status, body: json }
  }

  const data = async <T>(method: string, path: string, options: RequestOptions = {}): Promise<T> => {
    const reply = await body(method, path, options)
    return reply.body === undefined ? (undefined as T) : unwrap<T>(reply.body, reply.status)
  }

  /** The unwrapped data with the status, for routes whose 2xx codes differ in meaning (202 Accepted vs 200). */
  const withStatus = async <T>(method: string, path: string, options: RequestOptions = {}): Promise<{ status: number; data: T | undefined }> => {
    const reply = await body(method, path, options)
    return { status: reply.status, data: reply.body === undefined ? undefined : unwrap<T>(reply.body, reply.status) }
  }

  const envelope = async <E>(method: string, path: string, options: RequestOptions = {}): Promise<E> => {
    const reply = await body(method, path, options)
    if (reply.body === undefined) throw new DomainError(malformedFailure(reply.status))
    return reply.body as E
  }

  const freshToken = async (): Promise<string | null> => {
    const session = deps.sessions.load()
    if (session === null) return null
    if (isAccessExpiring(session, deps.now())) await deps.refresh(session.accessToken)
    return deps.sessions.load()?.accessToken ?? null
  }

  // A stream the server closed with 401: renew even when the token does not look expiring, then reattach.
  const renewToken = async (): Promise<string | null> => {
    const session = deps.sessions.load()
    if (session === null) return null
    await deps.refresh(session.accessToken)
    return deps.sessions.load()?.accessToken ?? null
  }

  return {
    envelope,
    withStatus,
    /** The reply itself, after the 401 retry and error mapping: a file download (`exactBodyTo`) has no JSON to unwrap. */
    raw: (method: string, path: string, options: RequestOptions = {}) => request(method, path, options) as Promise<ExactResponse>,
    /** A new Idempotency-Key, for a write sent outside `request` (the chat stream). */
    newKey: () => uuid(),
    urlOf,
    freshToken,
    renewToken,
    get: <T>(path: string, options?: RequestOptions) => data<T>('GET', path, options),
    post: <T = void>(path: string, options?: RequestOptions) => data<T>('POST', path, options),
    patch: <T>(path: string, options?: RequestOptions) => data<T>('PATCH', path, options),
    put: <T = void>(path: string, options?: RequestOptions) => data<T>('PUT', path, options),
    delete: (path: string, options?: RequestOptions) => data<void>('DELETE', path, options),
  }
}
