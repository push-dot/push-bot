import { getExpoPushTokenAsync } from '@exact/push/expo'
import type { SecretStore } from './auth/session-store'
import type { PushExchange } from './push-devices'
import { createServices, type Services } from './services'

// No default: Exact refuses to build without a value, so a release never falls back to staging. `bun run xtask exact` gives
// development builds staging and refuses a release build that names no server.
export const API_ORIGIN = import.meta.env.PUSH_BOT_API_ORIGIN

export const API_BASE_URL = `${API_ORIGIN}/api/v1`

// The EAS project whose APNs key Expo sends this app's pushes with; unset, no device registers. Not a secret.
const EAS_PROJECT_ID = import.meta.env.PUSH_BOT_EAS_PROJECT_ID ?? ''
// The build states its APNs environment (Exact cannot read it): 1 for a simulator or development profile.
const APNS_SANDBOX = import.meta.env.APNS_SANDBOX ?? ''

const exchangePush: PushExchange = async (subscription) =>
  (await getExpoPushTokenAsync(subscription, { extra: { eas: { projectId: EAS_PROJECT_ID } } }, { development: APNS_SANDBOX === '1' })).data

let services: Services | null = null

export const servicesFor = (store: SecretStore) => {
  services ??= createServices({ store, baseUrl: API_BASE_URL, fetch: (url, init) => fetch(url, init), now: () => Date.now(), exchangePush })
  return services
}
