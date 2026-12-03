// What a picked file may be, and the words for upload and share outcomes (fo-mobile features/chat and features/my
// constants, 9d2047a4).

/** A file the picker copied into the app (`input type="file"`'s `change`). */
export type Picked = { path: string; name: string; type: string; size: number }

export type UploadPurpose = 'chat' | 'material'

const MB = 1024 * 1024

// shortcut: fo-mobile and push-be take 20 MB, but Exact's `readFile` answers at most 16 MiB (reference.md, copyFile)
// and the multipart body has to be read to be framed; raise this to 20 MB when Exact can append one app file to
// another without reading it, or take a list of parts in `exactBodyFrom` (Exact feedback note, 2026-12-03).
export const MAX_UPLOAD_BYTES = 16 * MB

const NAMES: Record<UploadPurpose, RegExp> = {
  chat: /\.(pdf|docx|txt|md)$/i,
  material: /\.(pdf|docx)$/i,
}

// push-be `sources.kind`: fo-mobile sends RESUME for every upload (features/sources SOURCE_UPLOAD_KIND).
export const SOURCE_UPLOAD_KIND = 'RESUME'

// fo-mobile SOURCE_DEFAULT_MIME; push-be refuses a type outside its list, and `.md` often comes with none.
const MIME_BY_EXT: Record<string, string> = {
  pdf: 'application/pdf',
  docx: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  txt: 'text/plain',
  md: 'text/markdown',
}

// The name decides first: it passed the name check, and push-be refuses a type outside its list (iOS may say text/x-markdown).
export const mimeOf = (p: Picked) => MIME_BY_EXT[p.name.split('.').pop()?.toLowerCase() ?? ''] || p.type || 'application/octet-stream'

export const UPLOAD_COPY = {
  rejected: { title: '올릴 수 없는 파일이에요', chat: 'PDF, Word, 텍스트 파일만 올릴 수 있어요.', material: 'PDF, Word 파일만 올릴 수 있어요.' },
  tooBig: { title: `${MAX_UPLOAD_BYTES / MB}MB까지 올릴 수 있어요`, body: '크기를 줄여서 다시 올려 주세요.' },
  failed: { title: '파일을 올리지 못했어요', body: '네트워크를 확인하고 다시 올려 주세요.' },
  // push-be sources.ts SOURCE_QUOTA: a 413 with details.reason UPLOAD_QUOTA is the account's file count or total size, not this file's.
  quota: { title: '파일을 더 올릴 수 없어요', body: '올릴 수 있는 파일 수나 용량을 다 썼어요.' },
} as const

export type UploadRefusal = { title: string; body: string }

export type UploadFailure = 'tooBig' | 'quota' | 'rejected' | 'failed'

const UPLOAD_QUOTA = 'UPLOAD_QUOTA'

/** Why push-be did not take an upload: the account's quota or a file too large (413), a type it refuses (400, 415, 422), or anything else. */
export const uploadFailureKind = (status: number, reason?: unknown): UploadFailure =>
  status === 413 ? (reason === UPLOAD_QUOTA ? 'quota' : 'tooBig') : status === 400 || status === 415 || status === 422 ? 'rejected' : 'failed'

export const uploadFailureOf = (status: number, purpose: UploadPurpose, reason?: unknown): UploadRefusal => {
  const kind = uploadFailureKind(status, reason)
  return kind === 'rejected' ? { title: UPLOAD_COPY.rejected.title, body: UPLOAD_COPY.rejected[purpose] } : UPLOAD_COPY[kind]
}

/** Why a picked file cannot go up, or null when it can. */
export const refusalOf = (p: Picked, purpose: UploadPurpose): UploadRefusal | null => {
  if (!NAMES[purpose].test(p.name)) return { title: UPLOAD_COPY.rejected.title, body: UPLOAD_COPY.rejected[purpose] }
  if (p.size > MAX_UPLOAD_BYTES) return UPLOAD_COPY.tooBig
  return null
}

export const SHARE_COPY = {
  failed: '파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요.',
  notFinalized: '아직 마무리되지 않은 서류라 공유할 수 없어요.',
  openFailed: '파일을 열지 못했어요',
} as const

export const DOCUMENT_NOT_FINALIZED = 'DOCUMENT_NOT_FINALIZED'

export const pdfName = (name: string) => `${name.replace(/\.(pdf|docx?|hwpx?|txt|md)$/i, '')}.pdf`

const MAX_NAME_BYTES = 200

const cutToBytes = (text: string, max: number) => {
  const encoder = new TextEncoder()
  let out = ''
  for (const ch of text) {
    if (encoder.encode(out + ch).length > max) break
    out += ch
  }
  return out
}

/** A file name safe to put in an app path: the share sheet shows it, so keep the person's words, cut under the
 * 255-byte name limit with its extension kept. */
export const fileNameOf = (name: string) => {
  const unsafe = (c: string) => c === '/' || c === '\\' || c.charCodeAt(0) < 32 || c.charCodeAt(0) === 127
  const safe =
    [...name]
      .map((c) => (unsafe(c) ? '_' : c))
      .join('')
      .replace(/^\.+/, '')
      .trim() || 'file'
  if (new TextEncoder().encode(safe).length <= MAX_NAME_BYTES) return safe
  const dot = safe.lastIndexOf('.')
  const ext = dot > 0 && safe.length - dot <= 10 ? safe.slice(dot) : ''
  return `${cutToBytes(safe.slice(0, safe.length - ext.length), MAX_NAME_BYTES - ext.length)}${ext}`
}

export type ShareKind = 'artifact' | 'source' | 'profile' | 'document'

/** fo-mobile: an artifact that will not open alerts "파일을 열지 못했어요"; a share that fails toasts why. */
export const shareErrorOf = (kind: ShareKind, code: string): { title: string; body: string } =>
  kind === 'artifact'
    ? { title: SHARE_COPY.openFailed, body: TRY_LATER }
    : { title: '', body: code === DOCUMENT_NOT_FINALIZED ? SHARE_COPY.notFinalized : SHARE_COPY.failed }

export const TRY_LATER = '잠시 뒤에 다시 해 주세요.'
