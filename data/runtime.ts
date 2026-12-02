import type { SecretStore } from './auth/session-store'
import { createServices, type Services } from './services'

// staging is the default; a production build sets PUSH_BOT_API_ORIGIN=https://push-be.youngjoon568.workers.dev
export const API_ORIGIN = import.meta.env.PUSH_BOT_API_ORIGIN ?? 'https://push-be-staging.youngjoon568.workers.dev'

export const API_BASE_URL = `${API_ORIGIN}/api/v1`

let services: Services | null = null

export const servicesFor = (store: SecretStore) => {
  services ??= createServices({ store, baseUrl: API_BASE_URL, fetch: (url, init) => fetch(url, init), now: () => Date.now() })
  return services
}
