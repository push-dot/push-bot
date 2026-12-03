// Bracket- and string-aware scanning for the small slices of TS and Contract the parity tool reads.
// shortcut: not a real parser (no regex literals, no JSX text with quotes); upgrade to a TS AST if a style block misreads.

const CLOSER: Record<string, string> = { '(': ')', '{': '}', '[': ']' }

const skipString = (src: string, i: number) => {
  const quote = src[i]
  for (let j = i + 1; j < src.length; j++) {
    if (src[j] === '\\') j += 1
    else if (src[j] === quote) return j
  }
  return src.length - 1
}

// Index of the bracket that closes the one at `open`, or -1.
export const matchClose = (src: string, open: number) => {
  const stack: string[] = []
  for (let j = open; j < src.length; j++) {
    const ch = src[j] as string
    if (ch === '"' || ch === "'" || ch === '`') j = skipString(src, j)
    else if (ch === '/' && src[j + 1] === '/') j = src.indexOf('\n', j) < 0 ? src.length : src.indexOf('\n', j)
    else if (ch === '/' && src[j + 1] === '*') j = src.indexOf('*/', j) + 1
    else if (CLOSER[ch]) stack.push(CLOSER[ch])
    else if (ch === ')' || ch === '}' || ch === ']') {
      if (stack.pop() !== ch) return -1
      if (stack.length === 0) return j
    }
  }
  return -1
}

// Splits at `sep` characters that sit outside brackets and strings.
export const splitTop = (src: string, sep: (ch: string, i: number) => boolean) => {
  const parts: { text: string; at: number }[] = []
  let depth = 0
  let start = 0
  for (let j = 0; j < src.length; j++) {
    const ch = src[j] as string
    if (ch === '"' || ch === "'" || ch === '`') j = skipString(src, j)
    else if (ch === '/' && src[j + 1] === '/') j = src.indexOf('\n', j) < 0 ? src.length : src.indexOf('\n', j)
    else if (CLOSER[ch]) depth += 1
    else if (ch === ')' || ch === '}' || ch === ']') depth -= 1
    else if (depth === 0 && sep(ch, j)) {
      parts.push({ text: src.slice(start, j), at: start })
      start = j + 1
    }
  }
  parts.push({ text: src.slice(start), at: start })
  return parts.filter((p) => p.text.trim() !== '')
}

export const lineAt = (src: string, index: number) => src.slice(0, index).split('\n').length

export const stripComments = (src: string) => src.replace(/^\s*\/\/.*$/gm, '')
