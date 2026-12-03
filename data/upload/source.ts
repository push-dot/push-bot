import { mimeOf, type Picked, SOURCE_UPLOAD_KIND } from '../../domain/files'
import type { ApiClient } from '../api/client'
import { joinBytes, multipartFrame } from './multipart'

/** push-be `POST sources` 201 (services/core-api routes/sources.ts `createSource`). */
export type UploadedSource = { id: string; fileName: string; mimeType: string; size: number; status: string; jobId?: string }

export type UploadFs = {
  readFile(path: string): Promise<ArrayBuffer>
  writeFile(path: string, data: Uint8Array): Promise<void>
  appendFile(path: string, data: Uint8Array): Promise<void>
  mkdir(path: string): Promise<void>
  rm(path: string): Promise<void>
}

export type UploadDeps = { api: ApiClient; fs: UploadFs; boundary: () => string; nextId: () => string }

/** A native request holds at most 4 MiB with its URL and headers; a body past this goes from a file. */
export const INLINE_BODY_LIMIT = 4 * 1024 * 1024 - 64 * 1024

export const UPLOAD_DIR = 'app:/tmp/upload'

const ignore = () => undefined

// The chat's 파일에서 고르기 and the materials tab's 서류 올리기: one picked file becomes one source.
// iOS Files names a Korean file in decomposed jamo (NFD); push-be stores the name as sent, so it goes composed.
export const uploadSource = async ({ api, fs, boundary, nextId }: UploadDeps, picked: Picked): Promise<UploadedSource> => {
  const frame = multipartFrame(boundary(), { kind: SOURCE_UPLOAD_KIND }, { field: 'file', name: picked.name.normalize('NFC'), type: mimeOf(picked) })
  const headers = { 'Content-Type': frame.contentType }
  // The file is read whole, at most MAX_UPLOAD_BYTES (domain/files.ts says why); only the framed body goes from a file.
  const file = new Uint8Array(await fs.readFile(picked.path))
  if (frame.head.length + file.length + frame.tail.length <= INLINE_BODY_LIMIT) {
    return api.post<UploadedSource>('sources', { headers, bytes: joinBytes(frame.head, file, frame.tail) })
  }
  await fs.mkdir(UPLOAD_DIR).catch(ignore)
  const body = `${UPLOAD_DIR}/${nextId()}.multipart`
  try {
    await fs.writeFile(body, frame.head)
    await fs.appendFile(body, file)
    await fs.appendFile(body, frame.tail)
    return await api.post<UploadedSource>('sources', { headers, exactBodyFrom: body })
  } finally {
    await fs.rm(body).catch(ignore)
  }
}
