import type { Answer, Overlay, Sources } from './app.contract.d.ts'
import { API_ORIGIN } from './data/runtime'
import { applicationsSources } from './screens/applications/sources'
import { authSources } from './screens/auth/sources'
import { botsOverlay, botsSources } from './screens/bots/sources'
import { chatSources } from './screens/chat/sources'
import { materialsSources } from './screens/materials/sources'
import { meSources } from './screens/me/sources'

export const grants = `net.fetch ${API_ORIGIN}\nsecret.keep session\nsecret.keep invite`

const sources: Sources = {
  ...authSources,
  ...botsSources,
  ...chatSources,
  ...materialsSources,
  ...applicationsSources,
  ...meSources,
}

export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native)

export const overlay: Overlay = botsOverlay
