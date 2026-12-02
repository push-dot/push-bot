import { createAuthApi } from './api/auth'
import { createBotsApi } from './api/bots'
import { createApiClient, type FetchLike } from './api/client'
import { createMeApi } from './api/me'
import { createExchange } from './auth/exchange'
import { createInviteStore } from './auth/invite-store'
import { createRefresher } from './auth/refresher'
import { createSessionStore, type SecretStore } from './auth/session-store'
import { createEntry } from './entry'

/** The key the push registration (push-be #488) keeps this app's device token under; logout reads it. */
export const PUSH_TOKEN_SECRET = 'push-token'

// shortcut: the key is not granted until the push work (M8) registers tokens, so a read may throw; logout then sends no push token.
const pushTokenOf = (store: SecretStore) => {
  try {
    return store.get(PUSH_TOKEN_SECRET)
  } catch {
    return null
  }
}

export type ServiceDeps = {
  store: SecretStore
  baseUrl: string
  fetch: FetchLike
  now: () => number
  uuid?: () => string
}

export const createServices = ({ store, baseUrl, fetch: fetchFn, now, uuid }: ServiceDeps) => {
  const sessions = createSessionStore(store)
  const refresh = createRefresher({ sessions, exchange: createExchange(baseUrl, fetchFn), now })
  const api = createApiClient({ baseUrl, fetch: fetchFn, sessions, refresh, now, uuid })
  const entry = createEntry({ api, auth: createAuthApi(api), sessions, invites: createInviteStore(store), now })
  const me = createMeApi({ api, sessions, now, pushToken: () => pushTokenOf(store) })
  return { sessions, api, entry, bots: createBotsApi(api), me }
}

export type Services = ReturnType<typeof createServices>
