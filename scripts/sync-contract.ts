#!/usr/bin/env bun
import { join, resolve } from 'node:path'
import { pushFeCommit, showPushFe, writeOrCheck } from './lib/upstream'

const SOURCE_DIR = 'packages/api-client/src'
const TARGET_DIR = resolve(import.meta.dir, '../data/api/contract')

type Copy = { file: string; pick?: string[] }

const COPIES: Copy[] = [
  { file: 'bot-contract.ts' },
  { file: 'a2ui.ts' },
  { file: 'types.ts', pick: ['LinkKind', 'AiOptions', 'AccessMode', 'ChatIntent', 'ToolTier', 'ToolRunState', 'StreamEvent'] },
]

const isContinuation = (line: string) => /^(\s|\)|\}|\|)/.test(line)

const typeBlock = (lines: string[], name: string) => {
  const start = lines.findIndex((line) => line.startsWith(`export type ${name} `))
  if (start < 0) throw new Error(`export type ${name} not found`)
  let first = start
  while (first > 0 && /^(\/\*\*|\s\*)/.test(lines[first - 1] ?? '')) first -= 1
  let end = start + 1
  while (end < lines.length && isContinuation(lines[end] ?? '')) end += 1
  return lines.slice(first, end).join('\n')
}

const IMPORT_WORDS = new Set(['import', 'type', 'from'])

export const pickTypes = (source: string, names: string[]) => {
  const lines = source.split('\n')
  const body = names.map((name) => typeBlock(lines, name)).join('\n\n')
  const imports = lines.filter(
    (line) =>
      line.startsWith('import ') && [...line.matchAll(/\b(\w+)\b/g)].some(([word]) => !IMPORT_WORDS.has(word) && new RegExp(`\\b${word}\\b`).test(body)),
  )
  return `${imports.length ? `${imports.join('\n')}\n\n` : ''}${body}\n`
}

if (import.meta.main) {
  const commit = pushFeCommit()
  writeOrCheck(
    COPIES.map((copy) => {
      const source = showPushFe(`${SOURCE_DIR}/${copy.file}`)
      return {
        target: join(TARGET_DIR, copy.file),
        header: `// Copied from push-fe ${SOURCE_DIR}/${copy.file} at ${commit}${copy.pick ? ` (only ${copy.pick.join(', ')})` : ''}.\n// Do not edit. Run \`bun scripts/sync-contract.ts --write\` to copy again.\n`,
        body: copy.pick ? pickTypes(source, copy.pick) : source,
      }
    }),
  )
}
