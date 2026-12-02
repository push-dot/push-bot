import { API_BASE_URLS, apiEnvOf } from './api/config'
import type { SecretStore } from './auth/session-store'
import { createServices, type Services } from './services'

const PUSH_BOT_ENV = import.meta.env.PUSH_BOT_ENV ?? 'staging'

export const API_BASE_URL = API_BASE_URLS[apiEnvOf(PUSH_BOT_ENV)]

let services: Services | null = null

export const servicesFor = (store: SecretStore) => {
  services ??= createServices({ store, baseUrl: API_BASE_URL, fetch: (url, init) => fetch(url, init), now: () => Date.now() })
  return services
}
