import type { Result, Sources } from '../../app.contract.d.ts'
import { createCards } from '../../data/a2ui-cards'
import { servicesFor } from '../../data/runtime'
import { type ModelEdit, surfaceView } from '../../domain/a2ui'

export const a2uiSources = {
  a2uiView: ([surfaceId, kind, messages, edits, interactive, busy, newestResult]): Result<'a2uiView'> =>
    surfaceView({ surfaceId, kind, messages, edits: edits as ModelEdit[], interactive, busy, newestResult }),
  a2uiAnswer: ([botId, surfaceId, kind, messages, optionId, optionIds], store): Promise<Result<'a2uiAnswer'>> =>
    createCards(servicesFor(store).api).answer(botId, { surfaceId, kind, messages }, optionId, optionIds),
  a2uiRetry: ([botId, cardId], store): Promise<Result<'a2uiRetry'>> => createCards(servicesFor(store).api).retry(botId, cardId),
  // Only the preview route reads it, and only a test answers it.
  a2uiPreviewFrame: (): Result<'a2uiPreviewFrame'> => ({ surfaceId: '', kind: '', messages: '', newestResult: '' }),
} satisfies Partial<Sources>
