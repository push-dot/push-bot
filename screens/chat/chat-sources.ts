import type { Result, Sources } from '../../app.contract.d.ts'
import { a2uiSources } from '../../components/a2ui/sources'
import { fetchBot, findInChat } from '../../data/api/chat'
import { createDocsApi } from '../../data/api/docs'
import { changeState, undoChange } from '../../data/api/profile-changes'
import { createQuickStartApi } from '../../data/api/quick-start'
import { attachmentStage, draftInbox } from '../../data/attachments'
import { createChatSessions, type StreamFetch } from '../../data/chat-session'
import { createCopiedLinks } from '../../data/clipboard'
import { postingLinks } from '../../data/links'
import { createQuickStarts, loadMentionGroups } from '../../data/quick-start'
import type { servicesFor } from '../../data/runtime'
import type { UploadFs } from '../../data/upload/source'
import type { ModelEdit } from '../../domain/a2ui'
import { creditBanner, headerOf, REVIEW_COPY, type ReviewLine, refusalCleared, reviewView } from '../../domain/chat'
import { displayName } from '../../domain/docs'
import { type Picked, refusalOf, TRY_LATER } from '../../domain/files'
import type { BillingLike } from '../../domain/me'
import {
  changeView,
  filterMentions,
  firstMention,
  insertMention,
  type MentionGroup,
  mentionEmpty,
  mentionQuery,
  pickSections,
  quickStartsFor,
  withMaterial,
  withoutScheme,
} from '../../domain/quick-start'

type Store = Parameters<typeof servicesFor>[0]

export type ChatDeps = {
  servicesOf: typeof servicesFor
  now: () => number
  readClipboard: () => Promise<string>
  upload: (store: Store, fs: UploadFs, file: Picked) => Promise<string>
  streamFetch: StreamFetch
}

export const createChatSources = ({ servicesOf, now, readClipboard, upload, streamFetch }: ChatDeps) => {
  let chats: ReturnType<typeof createChatSessions> | null = null

  // The lines the review sheet shows, per bot: the chat puts them here and opens /bots/:botId/review (fo-mobile useReviewPage).
  const reviews = new Map<string, ReviewLine[]>()
  // The material a card's 바꾸기 names, per bot, for the change sheet's message.
  const changing = new Map<string, string>()
  // The plan as it was read when a send was refused for credits, per bot.
  const refusedAt = new Map<string, BillingLike>()

  const chatsOf = (store: Store) => {
    if (chats === null) {
      const { api, sessions } = servicesOf(store)
      const created = createChatSessions({
        api,
        stage: attachmentStage,
        fetch: streamFetch,
        now,
        upload: (fs, file) => upload(store, fs, file),
      })
      sessions.onSignInOrOut(() => {
        created.clearAll()
        reviews.clear()
        changing.clear()
        refusedAt.clear()
        draftInbox.clear()
      })
      chats = created
    }
    return chats
  }

  let quick: ReturnType<typeof createQuickStarts> | null = null
  const copied = createCopiedLinks(readClipboard)
  let mentionable: { at: number; groups: Promise<MentionGroup[]> } | null = null
  const MENTION_FRESH_MS = 30_000

  const quickOf = (store: Store) => {
    if (quick === null) {
      const { api, sessions } = servicesOf(store)
      const created = createQuickStarts(createQuickStartApi(api), () => new Date(now()))
      sessions.onSignInOrOut(() => {
        created.clear()
        mentionable = null
        copied.clear()
      })
      quick = created
    }
    return quick
  }

  // What an @ lists: read once and kept for a short while, so typing after the @ filters without a request per key.
  const mentionGroupsOf = (store: Store) => {
    const at = now()
    if (mentionable === null || at - mentionable.at > MENTION_FRESH_MS) {
      quickOf(store) // registers the sign-out reset that forgets these lists
      const groups = loadMentionGroups(createQuickStartApi(servicesOf(store).api), at)
      groups.catch(() => {
        mentionable = null
      })
      mentionable = { at, groups }
    }
    return mentionable.groups
  }

  return {
    ...a2uiSources,
    chatBot: async ([botId], store): Promise<Result<'chatBot'>> => headerOf(await fetchBot(servicesOf(store).api, botId)),
    chatThread: ([botId, step], store, storage) => chatsOf(store).thread(botId, step, storage.fs) as Promise<Result<'chatThread'>>,
    chatOlder: ([botId, _epoch, pages, want], store): Promise<Result<'chatOlder'>> => chatsOf(store).older(botId, pages, want),
    chatSend: ([botId, text], store): Promise<Result<'chatSend'>> => Promise.resolve(chatsOf(store).send(botId, text)),
    chatAnswer: ([botId, surfaceId, optionId, optionIds], store): Promise<Result<'chatAnswer'>> =>
      Promise.resolve(chatsOf(store).answer(botId, surfaceId, optionId, optionIds)),
    chatCardEdit: ([botId, surfaceId, edits], store): Promise<Result<'chatCardEdit'>> =>
      Promise.resolve(chatsOf(store).edit(botId, surfaceId, edits as ModelEdit[])),
    chatFlush: ([botId], store): Promise<Result<'chatFlush'>> => Promise.resolve(chatsOf(store).flush(botId)),
    chatStop: ([botId], store): Promise<Result<'chatStop'>> => chatsOf(store).stop(botId),
    chatClear: ([botId], store): Promise<Result<'chatClear'>> => chatsOf(store).clear(botId),
    chatMarked: ([botId, query, want, ordinal, _version, pages], store): Promise<Result<'chatMarked'>> =>
      chatsOf(store).marked(botId, query, want, ordinal, pages),
    chatGrant: async ([botId], store): Promise<Result<'chatGrant'>> => ({ ok: await chatsOf(store).grant(botId) }),
    // fo-mobile useChatLimit: the plan and its credits, read again when the chat shows or a send is refused for credits.
    // A failed read fails the resource, which keeps its last banner. A refusal keeps the composer locked until the plan
    // read after it shows more room (refusalCleared): a plan raised on the plan screen opens it when the chat shows again.
    chatCredits: async ([botId, refused, _active], store): Promise<Result<'chatCredits'>> => {
      const billing = await servicesOf(store).me.billing()
      if (!refused) refusedAt.delete(botId)
      else if (!refusedAt.has(botId)) refusedAt.set(botId, billing)
      const at = refusedAt.get(botId)
      return { ...creditBanner(billing), cleared: at !== undefined && refusalCleared(at, billing) }
    },
    chatConsent: async ([_botId, _step], store): Promise<Result<'chatConsent'>> => ({ off: await chatsOf(store).consentOff() }),
    chatMatches: ([botId, q], store): Promise<Result<'chatMatches'>> => findInChat(servicesOf(store).api, botId, q),
    chatStaged: ([botId, _step]): Promise<Result<'chatStaged'>> =>
      Promise.resolve({ items: attachmentStage.peek(botId).map((a) => ({ key: `${a.kind}-${a.id}`, title: displayName(a.title) })) }),
    chatUnstage: ([botId, key]): Promise<Result<'chatUnstage'>> => {
      const kept = attachmentStage.take(botId).filter((a) => `${a.kind}-${a.id}` !== key)
      for (const a of kept) attachmentStage.stage(botId, a)
      return Promise.resolve({ ok: true })
    },
    chatChips: ([kind]): Promise<Result<'chatChips'>> =>
      Promise.resolve({ items: quickStartsFor(kind).map(({ key, label, icon, instant }) => ({ key, label, icon, instant })) }),
    chatQuick: ([botId, key], store): Promise<Result<'chatQuick'>> => quickOf(store).read(botId, key),
    chatReadClipboard: async ([botId, key], store): Promise<Result<'chatReadClipboard'>> => {
      quickOf(store) // registers the sign-out reset that forgets a read link
      await copied.read(botId, key)
      return { ok: true }
    },
    chatCopiedLink: async ([botId]): Promise<Result<'chatCopiedLink'>> => {
      const url = await copied.of(botId)
      return { url, label: withoutScheme(url) }
    },
    chatQuickStart: async ([botId, key, ids, url, chips, option, docId, task, custom], store): Promise<Result<'chatQuickStart'>> => {
      const chat = chatsOf(store)
      try {
        return await quickOf(store).send(botId, key, { ids, url, chips, option, docId, task, custom }, (text, extra) => chat.send(botId, text, extra))
      } catch {
        return { ok: false }
      }
    },
    chatMentionAt: ([draft]): Promise<Result<'chatMentionAt'>> => {
      const query = mentionQuery(draft)
      return Promise.resolve({ open: query !== null, query: query ?? '' })
    },
    // The @ lists are read once per bot while an @ is open, so a key typed while they are out shares the read.
    chatMentionLists: async (_args, store): Promise<Result<'chatMentionLists'>> => {
      try {
        return { open: true, empty: '', groups: await mentionGroupsOf(store), firstId: '' }
      } catch {
        return { open: false, empty: '', groups: [], firstId: '' }
      }
    },
    chatMentions: ([query, lists]): Promise<Result<'chatMentions'>> => {
      if (!lists.open) return Promise.resolve({ open: false, empty: '', groups: [], firstId: '' })
      const groups = filterMentions(lists.groups as MentionGroup[], query)
      return Promise.resolve({ open: true, empty: groups.length === 0 ? mentionEmpty(query) : '', groups, firstId: firstMention(groups, query)?.id ?? '' })
    },
    // fo-mobile puts only the title in place of the typed @query. A posting is also staged as before (#14); a file or a link is not.
    chatMention: ([botId, kind, id, title, draft]): Promise<Result<'chatMention'>> => {
      if (kind === 'posting') attachmentStage.stage(botId, { kind, id, title })
      return Promise.resolve({ draft: insertMention(draft, title) })
    },
    // 파일에서 고르기 (fo-mobile useAttachFile, attachDraftFile): the picked file waits as the draft's one file and
    // goes up only when its message is sent, so a file taken off or never sent leaves nothing in the materials.
    chatAttach: ([botId, path, name, type, size]): Promise<Result<'chatAttach'>> => {
      const file = { path, name, type, size }
      const refusal = refusalOf(file, 'chat')
      const reply = { ok: refusal === null, id: '', name: file.name, errorTitle: refusal?.title ?? '', errorBody: refusal?.body ?? '' }
      if (reply.ok) attachmentStage.stage(botId, { kind: 'picked', id: 'file', title: name, file })
      return Promise.resolve(reply)
    },
    chatPostingLink: ([postingId]): Promise<Result<'chatPostingLink'>> => {
      const { app, web } = postingLinks(postingId)
      return Promise.resolve({ appUrl: app, webUrl: web })
    },
    // 자료 고르기: the uploaded files and the bookmarked postings; a list that fails is left out, as fo-mobile's queries are.
    chatPickList: async ([_botId], store): Promise<Result<'chatPickList'>> => {
      const api = createQuickStartApi(servicesOf(store).api)
      const [docs, postings] = await Promise.all([api.documents().catch(() => []), api.bookmarks().catch(() => [])])
      return { sections: pickSections(docs, postings, new Date(now())) }
    },
    chatConvert: async ([documentId], store): Promise<Result<'chatConvert'>> => {
      try {
        // fo-mobile convertDocumentProfile, as the materials tab sends it.
        const made = (await createDocsApi(servicesOf(store).api).convert(documentId)).documentId ?? ''
        return { ok: made !== '', documentId: made }
      } catch {
        return { ok: false, documentId: '' }
      }
    },
    chatChangeOpen: ([botId, label]): Promise<Result<'chatChangeOpen'>> => {
      changing.set(botId, label)
      return Promise.resolve({ ok: true })
    },
    chatChange: async ([botId, step], store): Promise<Result<'chatChange'>> => {
      const api = createQuickStartApi(servicesOf(store).api)
      const docs = step === 'docs' ? await api.documents().catch(() => []) : []
      const postings = step === 'bookmarks' ? await api.bookmarks().catch(() => []) : []
      return changeView(step, changing.get(botId) ?? '', docs, postings, new Date(now()))
    },
    chatDraftAdd: ([botId, text]): Promise<Result<'chatDraftAdd'>> => {
      draftInbox.add(botId, text)
      return Promise.resolve({ draft: '' })
    },
    chatDraftTake: ([botId, draft]): Promise<Result<'chatDraftTake'>> => Promise.resolve({ draft: draftInbox.take(botId).reduce(withMaterial, draft) }),
    chatOpenReview: ([botId, lines]): Promise<Result<'chatOpenReview'>> => {
      reviews.set(botId, lines)
      return Promise.resolve({ ok: true })
    },
    chatReview: ([botId]): Promise<Result<'chatReview'>> => Promise.resolve({ title: REVIEW_COPY.title, rows: reviewView(reviews.get(botId) ?? []) }),
    // The profile changes the thread's lines offer to put back: one read each, together.
    profileChanges: ([ids], store): Promise<Result<'profileChanges'>> =>
      // fo-mobile useProfileUndo hides 되돌리기 only for a change the server no longer has (404): a failed read keeps it.
      Promise.all(ids.map(async (id) => ({ id, state: await changeState(servicesOf(store).api, id).catch(() => 'open'), error: '' }))),
    undoProfileChange: async ([changeId], store): Promise<Result<'undoProfileChange'>> => {
      const { state, failed } = await undoChange(servicesOf(store).api, changeId)
      return { id: changeId, state, error: failed ? TRY_LATER : '' }
    },
  } satisfies Partial<Sources>
}
