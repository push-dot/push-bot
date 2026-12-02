#!/usr/bin/env bun
import { resolve } from 'node:path'
import { pushFeCommit, showPushFe, writeOrCheck } from './lib/upstream'

const SOURCE_DIR = 'packages/shared/src/legal/md/app'
const TARGET = resolve(import.meta.dir, '../components/terms/documents.json')
const KEYS = ['termsOfService', 'privacyConsent', 'marketingConsent', 'privacyPolicy'] as const

// A block is what Markdown calls one: tables and lists hold no blank line, so a split at blank lines keeps them whole.
export const legalDocument = (markdown: string) => {
  const [title = '', effective = '', ...blocks] = markdown
    .split(/\n{2,}/)
    .map((block) => block.trim())
    .filter(Boolean)
  return { title: title.replace(/^#\s+/, ''), effective, blocks }
}

if (import.meta.main) {
  const commit = pushFeCommit()
  const documents = Object.fromEntries(KEYS.map((key) => [key, legalDocument(showPushFe(`${SOURCE_DIR}/${key}.md`))]))
  writeOrCheck([{ target: TARGET, header: '', body: `${JSON.stringify({ source: `push-fe ${SOURCE_DIR} at ${commit}`, documents }, null, 1)}\n` }])
}
