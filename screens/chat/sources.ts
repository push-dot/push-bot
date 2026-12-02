import type { Result, Sources } from '../../app.contract.d.ts'
import { a2uiSources } from '../../components/a2ui/sources'
import { fetchBot, findInChat } from '../../data/api/chat'
import { createQuickStartApi, MENTION_BOOKMARK_LIMIT } from '../../data/api/quick-start'
import { attachmentStage } from '../../data/attachments'
import { createChatSessions } from '../../data/chat-session'
import { createQuickStarts, mentionItems } from '../../data/quick-start'
import { servicesFor } from '../../data/runtime'
import type { ModelEdit } from '../../domain/a2ui'
import { headerOf } from '../../domain/chat'
import { filterMentions, insertMention, mentionEmpty, mentionQuery, quickStartsFor } from '../../domain/quick-start'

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

let quick: ReturnType<typeof createQuickStarts> | null = null
let bookmarks: { at: number; rows: Promise<ReturnType<typeof mentionItems>> } | null = null
const MENTION_FRESH_MS = 30_000

const quickOf = (store: Parameters<typeof servicesFor>[0]) => {
  if (quick === null) {
    const { api, sessions } = servicesFor(store)
    const created = createQuickStarts(createQuickStartApi(api), () => new Date())
    sessions.onSignInOrOut(() => {
      created.clear()
      bookmarks = null
    })
    quick = created
  }
  return quick
}

// The bookmarked postings an @ lists: read once and kept for a short while, so typing after the @ filters without a request per key.
const mentionRows = (store: Parameters<typeof servicesFor>[0]) => {
  const now = Date.now()
  if (bookmarks === null || now - bookmarks.at > MENTION_FRESH_MS) {
    const rows = createQuickStartApi(servicesFor(store).api).bookmarks(MENTION_BOOKMARK_LIMIT).then(mentionItems)
    rows.catch(() => {
      bookmarks = null
    })
    bookmarks = { at: now, rows }
  }
  return bookmarks.rows
}

export const chatSources = {
  ...a2uiSources,
  chatBot: async ([botId], store): Promise<Result<'chatBot'>> => headerOf(await fetchBot(servicesFor(store).api, botId)),
  chatThread: ([botId, step], store) => chatsOf(store).thread(botId, step) as Promise<Result<'chatThread'>>,
  chatOlder: ([botId, _epoch, pages, want], store): Promise<Result<'chatOlder'>> => chatsOf(store).older(botId, pages, want),
  chatSend: ([botId, text], store): Promise<Result<'chatSend'>> => Promise.resolve(chatsOf(store).send(botId, text)),
  chatAnswer: ([botId, surfaceId, optionId, optionIds], store): Promise<Result<'chatAnswer'>> =>
    Promise.resolve(chatsOf(store).answer(botId, surfaceId, optionId, optionIds)),
  chatCardEdit: ([botId, surfaceId, edits], store): Promise<Result<'chatCardEdit'>> =>
    Promise.resolve(chatsOf(store).edit(botId, surfaceId, edits as ModelEdit[])),
  chatFlush: ([botId], store): Promise<Result<'chatFlush'>> => Promise.resolve(chatsOf(store).flush(botId)),
  chatStop: ([botId], store): Promise<Result<'chatStop'>> => chatsOf(store).stop(botId),
  chatClear: ([botId], store): Promise<Result<'chatClear'>> => chatsOf(store).clear(botId),
  chatMarked: ([botId, query, want, ordinal], store): Promise<Result<'chatMarked'>> => chatsOf(store).marked(botId, query, want, ordinal),
  chatGrant: async ([botId], store): Promise<Result<'chatGrant'>> => ({ ok: await chatsOf(store).grant(botId) }),
  chatConsent: async ([_botId, _step], store): Promise<Result<'chatConsent'>> => ({ off: await chatsOf(store).consentOff() }),
  chatMatches: ([botId, q], store): Promise<Result<'chatMatches'>> => findInChat(servicesFor(store).api, botId, q),
  chatStaged: ([botId, _step]): Promise<Result<'chatStaged'>> =>
    Promise.resolve({ items: attachmentStage.peek(botId).map((a) => ({ key: `${a.kind}-${a.id}`, title: a.title })) }),
  chatUnstage: ([botId, key]): Promise<Result<'chatUnstage'>> => {
    const kept = attachmentStage.take(botId).filter((a) => `${a.kind}-${a.id}` !== key)
    for (const a of kept) attachmentStage.stage(botId, a)
    return Promise.resolve({ ok: true })
  },
  chatChips: ([kind]): Promise<Result<'chatChips'>> =>
    Promise.resolve({ items: quickStartsFor(kind).map(({ key, label, icon, instant }) => ({ key, label, icon, instant })) }),
  chatQuick: ([botId, key], store): Promise<Result<'chatQuick'>> => quickOf(store).read(botId, key),
  chatQuickStart: async ([botId, key, ids, url, chips, option, docId, task, custom], store): Promise<Result<'chatQuickStart'>> => {
    const chat = chatsOf(store)
    try {
      return await quickOf(store).send(botId, key, { ids, url, chips, option, docId, task, custom }, (text, extra) => chat.send(botId, text, extra))
    } catch {
      return { ok: false }
    }
  },
  chatMentions: async ([draft], store): Promise<Result<'chatMentions'>> => {
    const query = mentionQuery(draft)
    if (query === null) return { open: false, empty: '', items: [] }
    try {
      const items = filterMentions(await mentionRows(store), query)
      return { open: true, empty: items.length === 0 ? mentionEmpty(query) : '', items }
    } catch {
      return { open: false, empty: '', items: [] }
    }
  },
  // A picked posting is attached like one picked in the materials tab (the chat's staged chips), and its title replaces the typed @query.
  chatMention: ([botId, id, title, draft]): Promise<Result<'chatMention'>> => {
    attachmentStage.stage(botId, { kind: 'posting', id, title })
    return Promise.resolve({ draft: insertMention(draft, title) })
  },
} satisfies Partial<Sources>
