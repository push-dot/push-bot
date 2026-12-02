import type { Result, Sources } from '../../app.contract.d.ts'
import { type ModelEdit, surfaceView, withModel } from '../../domain/a2ui'

export const a2uiSources = {
  a2uiView: ([surfaceId, kind, messages, edits, interactive, busy, newestResult]): Result<'a2uiView'> =>
    surfaceView({ surfaceId, kind, messages, edits: edits as ModelEdit[], interactive, busy, newestResult }),
  // Only the test harness reads these, and only a test answers a2uiPreviewFrame: the app draws nothing from them.
  a2uiPreviewFrame: (): Result<'a2uiPreviewFrame'> => ({ surfaceId: '', kind: '', messages: '', newestResult: '' }),
  a2uiPreviewAnswered: ([surfaceId, messages, picked]): Result<'a2uiPreviewAnswered'> => ({
    messages: JSON.stringify(withModel(JSON.parse(messages), surfaceId, { open: false, picked })),
  }),
} satisfies Partial<Sources>
