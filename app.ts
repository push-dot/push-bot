import type { Answer, Overlay, Sources } from './app.contract.d.ts'
import { filesSources } from './components/files/sources'
import { API_ORIGIN } from './data/runtime'
import { applicationsSources } from './screens/applications/sources'
import { authSources } from './screens/auth/sources'
import { botsOverlay, botsSources } from './screens/bots/sources'
import { chatSources } from './screens/chat/sources'
import { materialsSources } from './screens/materials/sources'
import { meSources } from './screens/me/sources'

// Picked files are read to frame their upload (data/upload); uploads past 4 MiB and downloads for the share sheet
// (data/files) live in app files.
export const grants = `net.fetch ${API_ORIGIN}
secret.keep session
secret.keep invite
fs.read app:/tmp/picked
fs.read app:/tmp/upload
fs.write app:/tmp/upload
fs.read app:/cache/share
fs.write app:/cache/share`

const sources: Sources = {
  ...authSources,
  ...botsSources,
  ...chatSources,
  ...materialsSources,
  ...applicationsSources,
  ...meSources,
  ...filesSources,
}

export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native)

export const overlay: Overlay = botsOverlay
