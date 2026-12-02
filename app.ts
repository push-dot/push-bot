import type { Answer, Result, Sources, Store } from './app.contract.d.ts'
import { API_BASE_URLS, apiEnvOf } from './data/api/config'
import { createServices, type Services } from './data/services'
import { accessOf } from './domain/access'

const PUSH_BOT_ENV = import.meta.env.PUSH_BOT_ENV ?? 'staging'
const API_BASE_URL = API_BASE_URLS[apiEnvOf(PUSH_BOT_ENV)]
const STAGING_ORIGIN = 'https://push-be-staging.youngjoon568.workers.dev'
const PRODUCTION_ORIGIN = 'https://push-be.youngjoon568.workers.dev'

export const grants = `net.fetch ${STAGING_ORIGIN}\nnet.fetch ${PRODUCTION_ORIGIN}\nsecret.keep session`

let services: Services | null = null

const servicesFor = (store: Store) => {
  services ??= createServices({ store, baseUrl: API_BASE_URL, fetch: (url, init) => fetch(url, init), now: () => Date.now() })
  return services
}

const sources: Sources = {
  // shortcut: admission is always granted until push-be exposes the invite check (plan §9); swap 'admitted' for that answer then.
  access: (_args, store): Result<'access'> => accessOf(servicesFor(store).sessions.load(), 'admitted'),
}

export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native)
