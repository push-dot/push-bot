import type { Answer, Overlay, Sources } from './app.contract.d.ts'
import { pushSources } from './components/push/sources'
import { API_ORIGIN } from './data/runtime'
import { applicationsSources } from './screens/applications/sources'
import { authSources } from './screens/auth/sources'
import { botsOverlay, botsSources } from './screens/bots/sources'
import { chatSources } from './screens/chat/sources'
import { materialsSources } from './screens/materials/sources'
import { meOverlay, meSources } from './screens/me/sources'

// Push: the notifications prompt, the APNs registration, and Expo's token exchange (data/push-devices).
// Picked files are read to frame their upload (data/upload); uploads past 4 MiB and downloads for the share sheet
// (data/files) live in app files.
export const grants = `net.fetch ${API_ORIGIN}
net.fetch https://exp.host
device.notifications purpose.notifications
device.push
secret.keep session
secret.keep invite
secret.keep push-token
fs.read app:/tmp/picked
fs.read app:/tmp/upload
fs.write app:/tmp/upload
fs.read app:/cache/share
fs.write app:/cache/share
clipboard.read`

type RustSource = 'termsDocument'

const sources: Omit<Sources, RustSource> = {
  ...authSources,
  ...botsSources,
  ...chatSources,
  ...materialsSources,
  ...applicationsSources,
  ...meSources,
  ...pushSources,
  setTimeOffset: () => ({ ok: true }),
}

export const answer: Answer = (source, args, store, storage, native) => (sources as Sources)[source](args, store, storage, native)

export const overlay: Overlay = (source, args, shown, writes) => botsOverlay(source, args, shown, writes) ?? meOverlay(source, args, shown, writes)
