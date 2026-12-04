import { readText } from '@exact/clipboard'
import { uploadSourceId } from '../../components/files/sources'
import { servicesFor } from '../../data/runtime'
import { createChatSources } from './chat-sources'

export const chatSources = createChatSources({
  servicesOf: servicesFor,
  now: () => Date.now(),
  readClipboard: readText,
  upload: uploadSourceId,
  streamFetch: (url, init) => fetch(url, init),
})
