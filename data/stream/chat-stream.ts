import { type ChatAction, parseData } from '../../domain/chat'
import { type ExactStreamEvent, signalOf } from './exact-stream'

export const chatActionOf = (event: ExactStreamEvent): ChatAction | null => {
  const signal = signalOf(event)
  if (signal.type === 'open') return null
  if (signal.type === 'close') return { type: 'closed', reason: signal.reason }
  const frame = parseData(signal.data)
  return frame && { type: 'frame', event: frame }
}
