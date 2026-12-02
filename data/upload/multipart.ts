// A multipart/form-data body by hand: Exact has no FormData or Blob (survey.md, "no Blob or FormData").
// The file's bytes go between `head` and `tail`, so a large file can be framed in an app file instead of memory.

export type MultipartFile = { field: string; name: string; type: string }

export type MultipartFrame = { contentType: string; head: Uint8Array; tail: Uint8Array }

const CRLF = '\r\n'

// WHATWG's multipart/form-data encoding of a name: quotes and line breaks percent-encoded, the rest as UTF-8.
const quoted = (value: string) => `"${value.replace(/"/g, '%22').replace(/\r/g, '%0D').replace(/\n/g, '%0A')}"`

export const multipartFrame = (boundary: string, fields: Record<string, string>, file: MultipartFile): MultipartFrame => {
  const parts = Object.entries(fields).map(
    ([name, value]) => `--${boundary}${CRLF}Content-Disposition: form-data; name=${quoted(name)}${CRLF}${CRLF}${value}${CRLF}`,
  )
  const head = `${parts.join('')}--${boundary}${CRLF}Content-Disposition: form-data; name=${quoted(file.field)}; filename=${quoted(file.name)}${CRLF}Content-Type: ${file.type}${CRLF}${CRLF}`
  const encoder = new TextEncoder()
  return {
    contentType: `multipart/form-data; boundary=${boundary}`,
    head: encoder.encode(head),
    tail: encoder.encode(`${CRLF}--${boundary}--${CRLF}`),
  }
}

export const joinBytes = (...chunks: Uint8Array[]) => {
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0))
  let at = 0
  for (const c of chunks) {
    out.set(c, at)
    at += c.length
  }
  return out
}
