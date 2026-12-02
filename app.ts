import type { Answer, Sources } from './app.contract.d.ts'
import { applicationsSources } from './screens/applications/sources'
import { authSources } from './screens/auth/sources'
import { botsSources } from './screens/bots/sources'
import { chatSources } from './screens/chat/sources'
import { materialsSources } from './screens/materials/sources'
import { meSources } from './screens/me/sources'

const STAGING_ORIGIN = 'https://push-be-staging.youngjoon568.workers.dev'
const PRODUCTION_ORIGIN = 'https://push-be.youngjoon568.workers.dev'

export const grants = `net.fetch ${STAGING_ORIGIN}\nnet.fetch ${PRODUCTION_ORIGIN}\nsecret.keep session`

const sources: Sources = {
  ...authSources,
  ...botsSources,
  ...chatSources,
  ...materialsSources,
  ...applicationsSources,
  ...meSources,
}

export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native)
