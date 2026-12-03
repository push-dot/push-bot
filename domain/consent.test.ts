import { describe, expect, test } from 'bun:test'
import documents from '../components/terms/documents.json'
import { LEGAL_VERSION, needsTerms } from './consent'

describe('legal version', () => {
  // The consent is recorded under LEGAL_VERSION, so it must name the version the shipped documents carry.
  test('every shipped document is the version a consent is recorded under', () => {
    for (const [key, doc] of Object.entries(documents.documents)) {
      expect(`${key} ${/버전 (\S+)/.exec(doc.effective)?.[1]}`).toBe(`${key} ${LEGAL_VERSION}`)
    }
  })
  test('terms signed under another version are asked again', () => {
    const terms = { version: '0.9', age14At: 'x', serviceTermsAt: 'x', privacyAt: 'x', marketing: false, marketingAt: null }
    expect(needsTerms({ terms })).toBe(true)
    expect(needsTerms({ terms: { ...terms, version: LEGAL_VERSION } })).toBe(false)
  })
})
