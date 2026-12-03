import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import documents from '../components/terms/documents.json'
import { legalVersion, VERSION_HEADER, versionBody } from '../scripts/sync-legal'
import { LEGAL_VERSION, needsTerms } from './consent'

describe('legal version', () => {
  // The generated file is what sync-legal --write would produce from the shipped documents.
  test('the generated version file matches the shipped documents', () => {
    expect(readFileSync(new URL('./legal-version.ts', import.meta.url), 'utf8')).toBe(VERSION_HEADER + versionBody(legalVersion(documents.documents)))
    expect(LEGAL_VERSION).toBe(legalVersion(documents.documents))
  })
  test('documents that disagree on a version, or name none, are refused', () => {
    expect(() => legalVersion({ a: { effective: '시행일 · 버전 1.0' }, b: { effective: '시행일 · 버전 2.0' } })).toThrow()
    expect(() => legalVersion({ a: { effective: '시행일' } })).toThrow()
    expect(legalVersion({ a: { effective: '시행일 · 버전 2.0' }, b: { effective: '시행일 · 버전 2.0' } })).toBe('2.0')
  })
  test('terms signed under another version are asked again', () => {
    const terms = { version: '0.9', age14At: 'x', serviceTermsAt: 'x', privacyAt: 'x', marketing: false, marketingAt: null }
    expect(needsTerms({ terms })).toBe(true)
    expect(needsTerms({ terms: { ...terms, version: LEGAL_VERSION } })).toBe(false)
  })
})
