import { createBotsApi } from './api/bots'
import { createApiClient, type FetchLike } from './api/client'
import { createExchange } from './auth/exchange'
import { createRefresher } from './auth/refresher'
import { createSessionStore, type SecretStore } from './auth/session-store'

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
  return { sessions, api, bots: createBotsApi(api) }
}

export type Services = ReturnType<typeof createServices>
