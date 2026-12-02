export type StagedAttachment = { kind: string; id: string; title: string }

// Materials picked in the materials tab wait here for the chat that opens next (fo-mobile's `attach`).
// Kept in memory on purpose: a staged pick is not worth surviving a launch.
export const createAttachmentStage = () => {
  const byBot = new Map<string, StagedAttachment[]>()
  return {
    stage: (botId: string, attachment: StagedAttachment) => {
      const kept = (byBot.get(botId) ?? []).filter((a) => !(a.kind === attachment.kind && a.id === attachment.id))
      byBot.set(botId, [...kept, attachment])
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
