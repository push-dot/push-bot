import { expect, test } from 'bun:test'
import { inviteCodeOf } from './bot-access'
import { needsTerms } from './consent'

test('an invite link or a bare code gives the upper-case code, anything else none', () => {
  expect(inviteCodeOf('pushbot://invite/abcd1234')).toBe('ABCD1234')
  expect(inviteCodeOf('/invite/abcd1234')).toBe('ABCD1234')
  expect(inviteCodeOf(' ABCD1234 ')).toBe('ABCD1234')
  expect(inviteCodeOf('pushbot://invite/short')).toBeNull()
  expect(inviteCodeOf('https://x.dev/invite/ABCD1234')).toBeNull()
})

test('terms are needed when any required stamp is missing or the version is old', () => {
  const terms = { version: '1.0', age14At: 'a', serviceTermsAt: 'b', privacyAt: 'c', marketing: false, marketingAt: null }
  expect(needsTerms({ terms })).toBe(false)
  expect(needsTerms({})).toBe(true)
  expect(needsTerms({ terms: { ...terms, privacyAt: null } })).toBe(true)
  expect(needsTerms({ terms: { ...terms, version: '0.9' } })).toBe(true)
})
