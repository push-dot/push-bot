// What a picked file may be, and the words for upload and share outcomes (fo-mobile features/chat and features/my
// constants, 9d2047a4).

/** A file the picker copied into the app (`input type="file"`'s `change`). */
export type Picked = { path: string; name: string; type: string; size: number }

export type UploadPurpose = 'chat' | 'material'

const MB = 1024 * 1024

// shortcut: fo-mobile takes 20 MB, but Exact's `readFile` answers at most 16 MiB and the multipart body has to be
// read to be framed; raise this when Exact can append one file to another without reading it.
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

export const mimeOf = (p: Picked) => p.type || MIME_BY_EXT[p.name.split('.').pop()?.toLowerCase() ?? ''] || 'application/octet-stream'

export const UPLOAD_COPY = {
  rejected: { title: '올릴 수 없는 파일이에요', chat: 'PDF, Word, 텍스트 파일만 올릴 수 있어요.', material: 'PDF, Word 파일만 올릴 수 있어요.' },
  tooBig: { title: `${MAX_UPLOAD_BYTES / MB}MB까지 올릴 수 있어요`, body: '크기를 줄여서 다시 올려 주세요.' },
  failed: { title: '파일을 올리지 못했어요', body: '네트워크를 확인하고 다시 올려 주세요.' },
} as const

export type UploadRefusal = { title: string; body: string }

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

/** A file name safe to put in an app path: the share sheet shows it, so keep the person's words. */
export const fileNameOf = (name: string) =>
  name
    .replace(/[/\\\0]/g, '_')
    .replace(/^\.+/, '')
    .trim() || 'file'

export type ShareKind = 'artifact' | 'source' | 'profile' | 'document'

/** fo-mobile: an artifact that will not open alerts "파일을 열지 못했어요"; a share that fails toasts why. */
export const shareErrorOf = (kind: ShareKind, code: string): { title: string; body: string } =>
  kind === 'artifact'
    ? { title: SHARE_COPY.openFailed, body: TRY_LATER }
    : { title: '', body: code === DOCUMENT_NOT_FINALIZED ? SHARE_COPY.notFinalized : SHARE_COPY.failed }

export const TRY_LATER = '잠시 뒤에 다시 해 주세요.'
