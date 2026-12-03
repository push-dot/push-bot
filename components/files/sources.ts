import type { Result, Sources, Store } from '../../app.contract.d.ts'
import { createFiles, type ShareTarget } from '../../data/files'
import { API_BASE_URL, servicesFor } from '../../data/runtime'
import { type UploadFs, uploadSource } from '../../data/upload/source'
import { DomainError } from '../../domain/errors'
import { type Picked, refusalOf, type ShareKind, shareErrorOf, type UploadPurpose, uploadFailureOf } from '../../domain/files'

// Unique across launches: app:/cache keeps what an earlier launch left.
let counter = 0
const nextId = () => `${Date.now().toString(36)}${(counter++).toString(36)}`

let files: ReturnType<typeof createFiles> | null = null
const filesOf = (store: Store) => {
  files ??= createFiles({ api: servicesFor(store).api, apiBase: API_BASE_URL, nextId })
  return files
}

const targetOf = (kind: ShareKind, ref: string, name: string, photo: boolean): ShareTarget => {
  switch (kind) {
    case 'artifact':
      return { kind, url: ref, name }
    case 'source':
      return { kind, id: ref, name }
    case 'document':
      return { kind, id: ref, name }
    case 'profile':
      return { kind, name, photo }
  }
}

const codeOf = (e: unknown) => (e instanceof DomainError ? e.failure.code : '')

/** One picked file up to `POST sources`, answering the new source's id: the chat sends it with its message. */
export const uploadSourceId = async (store: Parameters<typeof servicesFor>[0], fs: UploadFs, picked: Picked) =>
  (await uploadSource({ api: servicesFor(store).api, fs, boundary: () => `pushbot${nextId()}`, nextId }, picked)).id

/** Whether a picked file may go up, in the words fo-mobile alerts with (empty when it may). */
export const refusalReply = (purpose: UploadPurpose, picked: Picked): Result<'uploadFile'> => {
  const refusal = refusalOf(picked, purpose)
  return { ok: refusal === null, id: '', name: picked.name, errorTitle: refusal?.title ?? '', errorBody: refusal?.body ?? '' }
}

export const filesSources = {
  // Downloads with `exactBodyTo` into app:/cache/share; the view hands `path` to `share(files=…)`.
  saveFile: async ([kind, ref, name, photo], store, storage): Promise<Result<'saveFile'>> => {
    const k = kind as ShareKind
    try {
      const saved = await filesOf(store).save(storage.fs, targetOf(k, ref, name, photo))
      return { ok: true, path: saved.path, name: saved.name, errorTitle: '', errorBody: '' }
    } catch (e) {
      const error = shareErrorOf(k, codeOf(e))
      return { ok: false, path: '', name, errorTitle: error.title, errorBody: error.body }
    }
  },
  // The materials tab's 서류 올리기: the file goes up when picked (fo-mobile useUpload).
  uploadFile: async ([purpose, path, name, type, size], store, storage): Promise<Result<'uploadFile'>> => {
    const picked = { path, name, type, size }
    const refused = refusalReply(purpose as UploadPurpose, picked)
    if (!refused.ok) return refused
    try {
      return { ...refused, id: await uploadSourceId(store, storage.fs, picked) }
    } catch (e) {
      const failure = e instanceof DomainError ? e.failure : null
      const copy = uploadFailureOf(failure?.status ?? 0, purpose as UploadPurpose, failure?.details?.reason)
      return { ...refused, ok: false, errorTitle: copy.title, errorBody: copy.body }
    }
  },
} satisfies Partial<Sources>
