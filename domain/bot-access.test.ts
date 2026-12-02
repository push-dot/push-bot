import { expect, test } from 'bun:test'
import { needsTerms } from './consent'

test('terms are needed when any required stamp is missing or the version is old', () => {
  const terms = { version: '1.0', age14At: 'a', serviceTermsAt: 'b', privacyAt: 'c', marketing: false, marketingAt: null }
  expect(needsTerms({ terms })).toBe(false)
  expect(needsTerms({})).toBe(true)
  expect(needsTerms({ terms: { ...terms, privacyAt: null } })).toBe(true)
  expect(needsTerms({ terms: { ...terms, version: '0.9' } })).toBe(true)
})
