import type { Result, Sources, Storage, Store } from '../../app.contract.d.ts'
import { createFiles, type ShareTarget } from '../../data/files'
import { API_BASE_URL, servicesFor } from '../../data/runtime'
import { type UploadedSource, uploadSource } from '../../data/upload/source'
import { DomainError } from '../../domain/errors'
import { type Picked, refusalOf, type ShareKind, shareErrorOf, UPLOAD_COPY, type UploadPurpose } from '../../domain/files'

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

export type UploadReply = { ok: boolean; id: string; name: string; errorTitle: string; errorBody: string; source: UploadedSource | null }

/** One picked file up to `POST sources`, or why it did not go: the chat's attach and the materials tab's upload. */
export const uploadPicked = async (store: Store, storage: Storage, purpose: UploadPurpose, picked: Picked): Promise<UploadReply> => {
  const refusal = refusalOf(picked, purpose)
  if (refusal) return { ok: false, id: '', name: picked.name, errorTitle: refusal.title, errorBody: refusal.body, source: null }
  try {
    const source = await uploadSource({ api: servicesFor(store).api, fs: storage.fs, boundary: () => `pushbot${nextId()}`, nextId }, picked)
    return { ok: true, id: source.id, name: picked.name, errorTitle: '', errorBody: '', source }
  } catch (e) {
    const tooBig = e instanceof DomainError && e.failure.status === 413
    const copy = tooBig ? UPLOAD_COPY.tooBig : UPLOAD_COPY.failed
    return { ok: false, id: '', name: picked.name, errorTitle: copy.title, errorBody: copy.body, source: null }
  }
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
  uploadFile: async ([purpose, path, name, type, size], store, storage): Promise<Result<'uploadFile'>> => {
    const { source: _, ...reply } = await uploadPicked(store, storage, purpose as UploadPurpose, { path, name, type, size })
    return reply
  },
} satisfies Partial<Sources>
