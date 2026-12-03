import { expect, test } from 'bun:test'
import { fileNameOf, MAX_UPLOAD_BYTES, mimeOf, pdfName, refusalOf, shareErrorOf, uploadFailureOf } from './files'

const picked = (name: string, size = 10, type = '') => ({ path: 'app:/tmp/picked/1.bin', name, type, size })

test('chat takes PDF, Word and text; materials take PDF and Word; both stop at the size bound', () => {
  expect(refusalOf(picked('이력서.PDF'), 'chat')).toBeNull()
  expect(refusalOf(picked('notes.md'), 'chat')).toBeNull()
  expect(refusalOf(picked('notes.md'), 'material')?.body).toBe('PDF, Word 파일만 올릴 수 있어요.')
  expect(refusalOf(picked('photo.png'), 'chat')?.title).toBe('올릴 수 없는 파일이에요')
  expect(refusalOf(picked('a.pdf', MAX_UPLOAD_BYTES), 'chat')).toBeNull()
  expect(refusalOf(picked('a.pdf', MAX_UPLOAD_BYTES + 1), 'chat')?.title).toBe('16MB까지 올릴 수 있어요')
})

test('a missing type is read from the name, and names become safe file names', () => {
  expect(mimeOf(picked('a.md'))).toBe('text/markdown')
  expect(mimeOf(picked('a.pdf', 1, 'application/pdf'))).toBe('application/pdf')
  expect(mimeOf(picked('a'))).toBe('application/octet-stream')
  expect(pdfName('경력기술서.docx')).toBe('경력기술서.pdf')
  expect(fileNameOf('a/b\\c.pdf')).toBe('a_b_c.pdf')
  expect(fileNameOf('..')).toBe('file')
})

test('an artifact that will not open alerts; a share toasts why, an unfinished document in its own words', () => {
  expect(shareErrorOf('artifact', '')).toEqual({ title: '파일을 열지 못했어요', body: '잠시 뒤에 다시 해 주세요.' })
  expect(shareErrorOf('document', 'DOCUMENT_NOT_FINALIZED')).toEqual({ title: '', body: '아직 마무리되지 않은 서류라 공유할 수 없어요.' })
  expect(shareErrorOf('source', 'INTERNAL').body).toBe('파일을 공유하지 못했어요. 잠시 뒤에 다시 해 주세요.')
})

test('the name decides the type push-be is sent, so a .md tagged text/x-markdown still goes up as text/markdown', () => {
  expect(mimeOf(picked('a.md', 1, 'text/x-markdown'))).toBe('text/markdown')
  expect(mimeOf(picked('a.weird', 1, 'application/x-weird'))).toBe('application/x-weird')
})

test('a long name is cut under the file name limit with its extension, and control characters go', () => {
  const long = fileNameOf(`${'가'.repeat(120)}.pdf`)
  expect(new TextEncoder().encode(long).length).toBeLessThanOrEqual(200)
  expect(long.endsWith('.pdf')).toBe(true)
  expect(fileNameOf('a\nb.pdf')).toBe('a_b.pdf')
})

test('a refused upload says which: too large, a type push-be refuses, or anything else', () => {
  expect(uploadFailureOf(413, 'material').title).toBe('16MB까지 올릴 수 있어요')
  expect(uploadFailureOf(413, 'chat', 'UPLOAD_QUOTA')).toEqual({ title: '파일을 더 올릴 수 없어요', body: '올릴 수 있는 파일 수나 용량을 다 썼어요.' })
  expect(uploadFailureOf(400, 'material')).toEqual({ title: '올릴 수 없는 파일이에요', body: 'PDF, Word 파일만 올릴 수 있어요.' })
  expect(uploadFailureOf(500, 'chat').body).toBe('네트워크를 확인하고 다시 올려 주세요.')
})
