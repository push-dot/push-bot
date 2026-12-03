import type { Picked } from '../domain/files'

/** push-be bot-chat.ts MAX_ATTACHMENTS: a message carries at most this many, or the send is refused with 400. */
export const MAX_ATTACHMENTS = 10

/** A material, or (kind `picked`) a file picked in the chat, which goes up only when the message is sent. */
export type StagedAttachment = { kind: string; id: string; title: string; file?: Picked }

// Materials picked in the materials tab wait here for the chat that opens next (fo-mobile's `attach`).
// Kept in memory on purpose: a staged pick is not worth surviving a launch.
export const createAttachmentStage = () => {
  const byBot = new Map<string, StagedAttachment[]>()
  return {
    // fo-mobile attachDraftFile / attachDraftChip: a picked file replaces what was staged, and a material drops a picked file.
    // At most MAX_ATTACHMENTS: one more drops the oldest, as push-be refuses a message with more.
    stage: (botId: string, attachment: StagedAttachment) => {
      const kept = attachment.file ? [] : (byBot.get(botId) ?? []).filter((a) => !a.file && !(a.kind === attachment.kind && a.id === attachment.id))
      byBot.set(botId, [...kept, attachment].slice(-MAX_ATTACHMENTS))
    },
    peek: (botId: string): StagedAttachment[] => byBot.get(botId) ?? [],
    take: (botId: string): StagedAttachment[] => {
      const staged = byBot.get(botId) ?? []
      byBot.delete(botId)
      return staged
    },
    clear: () => byBot.clear(),
  }
}

export type AttachmentStage = ReturnType<typeof createAttachmentStage>

// One stage for the app: the chat tab reads it with `attachmentStage.peek(botId)` and `take(botId)`.
export const attachmentStage = createAttachmentStage()

// Text a sheet adds to a chat's draft (fo-mobile appendDraftText): the chat takes it when it shows again.
export const createDraftInbox = () => {
  const byBot = new Map<string, string[]>()
  return {
    add: (botId: string, text: string) => byBot.set(botId, [...(byBot.get(botId) ?? []), text]),
    take: (botId: string): string[] => {
      const texts = byBot.get(botId) ?? []
      byBot.delete(botId)
      return texts
    },
    clear: () => byBot.clear(),
  }
}

export const draftInbox = createDraftInbox()
