import { createAuthApi } from './api/auth'
import { createBotsApi } from './api/bots'
import { createApiClient, type FetchLike } from './api/client'
import { createExchange } from './auth/exchange'
import { createInviteStore } from './auth/invite-store'
import { createRefresher } from './auth/refresher'
import { createSessionStore, type SecretStore } from './auth/session-store'
import { createEntry } from './entry'

export type ServiceDeps = {
  store: SecretStore
  baseUrl: string
  fetch: FetchLike
  now: () => number
}

export const createServices = ({ store, baseUrl, fetch: fetchFn, now }: ServiceDeps) => {
  const sessions = createSessionStore(store)
  const refresh = createRefresher({ sessions, exchange: createExchange(baseUrl, fetchFn), now })
  const api = createApiClient({ baseUrl, fetch: fetchFn, sessions, refresh, now })
  const entry = createEntry({ api, auth: createAuthApi(api), sessions, invites: createInviteStore(store), now })
  return { sessions, api, entry, bots: createBotsApi(api) }
}

export type Services = ReturnType<typeof createServices>
