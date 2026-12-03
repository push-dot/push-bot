import { createAuthApi } from './api/auth'
import { createBotsApi } from './api/bots'
import { createApiClient, type FetchLike } from './api/client'
import { createMeApi } from './api/me'
import { createExchange } from './auth/exchange'
import { createInviteStore } from './auth/invite-store'
import { createRefresher } from './auth/refresher'
import { createSessionStore, type SecretStore } from './auth/session-store'
import { createEntry } from './entry'
import { createPushDevices, type PushExchange } from './push-devices'

export type ServiceDeps = {
  store: SecretStore
  baseUrl: string
  fetch: FetchLike
  now: () => number
  uuid?: () => string
  exchangePush?: PushExchange
}

const noExchange: PushExchange = async () => {
  throw new Error('push token exchange is not wired')
}

export const createServices = ({ store, baseUrl, fetch: fetchFn, now, uuid, exchangePush = noExchange }: ServiceDeps) => {
  const sessions = createSessionStore(store)
  const refresh = createRefresher({ sessions, exchange: createExchange(baseUrl, fetchFn), now })
  const api = createApiClient({ baseUrl, fetch: fetchFn, sessions, refresh, now, uuid })
  const push = createPushDevices({ api, store, exchange: exchangePush })
  const entry = createEntry({
    api,
    auth: createAuthApi(api),
    sessions,
    invites: createInviteStore(store),
    now,
    releasePush: push.release,
    refreshSettled: refresh.settled,
    forgetPush: push.forget,
  })
  const me = createMeApi({ api, sessions, now, releaseDevice: push.release })
  return { sessions, api, entry, bots: createBotsApi(api), me, push }
}

export type Services = ReturnType<typeof createServices>
