import { copiedLink, quickStartOf } from '../domain/quick-start'

// fo-mobile useCopiedLink reads the clipboard as the link sheet opens. Here only a press may read it (iOS asks the
// person first), so the chip press that opens the sheet starts the read and the sheet waits for it by Bot.
export const createCopiedLinks = (read: () => Promise<string>) => {
  const byBot = new Map<string, Promise<string>>()
  return {
    read: (botId: string, key: string) => {
      const link = quickStartOf(key)?.layout === 'link' ? read().then(copiedLink, () => '') : Promise.resolve('')
      byBot.set(botId, link)
      return link
    },
    of: (botId: string) => byBot.get(botId) ?? Promise.resolve(''),
    clear: () => byBot.clear(),
  }
}
