import type { Result, Sources } from '../../app.contract.d.ts'
import { fetchBot, findInChat } from '../../data/api/chat'
import { attachmentStage } from '../../data/attachments'
import { createChatSessions } from '../../data/chat-session'
import { servicesFor } from '../../data/runtime'
import { headerOf } from '../../domain/chat'

let chats: ReturnType<typeof createChatSessions> | null = null

const chatsOf = (store: Parameters<typeof servicesFor>[0]) => {
  if (chats === null) {
    const { api, sessions } = servicesFor(store)
    const created = createChatSessions({ api, stage: attachmentStage, fetch: (url, init) => fetch(url, init), now: () => Date.now() })
    sessions.onSignInOrOut(created.clearAll)
    chats = created
  }
  return chats
}

export const chatSources = {
  chatBot: async ([botId], store): Promise<Result<'chatBot'>> => headerOf(await fetchBot(servicesFor(store).api, botId)),
  chatThread: ([botId, step], store) => chatsOf(store).thread(botId, step) as Promise<Result<'chatThread'>>,
  chatOlder: ([botId, _epoch, pages, want], store): Promise<Result<'chatOlder'>> => chatsOf(store).older(botId, pages, want),
  chatSend: ([botId, text], store): Promise<Result<'chatSend'>> => Promise.resolve(chatsOf(store).send(botId, text)),
  chatFlush: ([botId], store): Promise<Result<'chatFlush'>> => Promise.resolve(chatsOf(store).flush(botId)),
  chatStop: ([botId], store): Promise<Result<'chatStop'>> => chatsOf(store).stop(botId),
  chatClear: ([botId], store): Promise<Result<'chatClear'>> => chatsOf(store).clear(botId),
  chatMarked: ([botId, query, want, ordinal], store): Promise<Result<'chatMarked'>> => chatsOf(store).marked(botId, query, want, ordinal),
  chatGrant: ([botId], store): Promise<Result<'chatGrant'>> => chatsOf(store).grant(botId),
  chatLater: ([botId], store): Promise<Result<'chatLater'>> => Promise.resolve(chatsOf(store).later(botId)),
  chatConsent: async ([_botId, _step], store): Promise<Result<'chatConsent'>> => ({ off: await chatsOf(store).consentOff() }),
  chatMatches: ([botId, q], store): Promise<Result<'chatMatches'>> => findInChat(servicesFor(store).api, botId, q),
  chatStaged: ([botId, _step]): Promise<Result<'chatStaged'>> =>
    Promise.resolve({ items: attachmentStage.peek(botId).map((a) => ({ key: `${a.kind}-${a.id}`, title: a.title })) }),
  chatUnstage: ([botId, key]): Promise<Result<'chatUnstage'>> => {
    const kept = attachmentStage.take(botId).filter((a) => `${a.kind}-${a.id}` !== key)
    for (const a of kept) attachmentStage.stage(botId, a)
    return Promise.resolve({ ok: true })
  },
} satisfies Partial<Sources>
