import { expect, test } from 'bun:test'
import { accessOf, needsConsent, needsPhone } from './access'

test('only an admitted account reaches the tabs; none and waitlisted wait', () => {
  expect(accessOf('ADMITTED').kind).toBe('admitted')
  expect(accessOf('WAITLISTED').kind).toBe('waiting')
  expect(accessOf('NONE').kind).toBe('waiting')
})

test('a signed-out person owes the phone step, or the terms step once a session exists', () => {
  expect(needsPhone()).toEqual({ kind: 'signedOut', step: 'phone', inviteFailed: false })
  expect(needsConsent()).toEqual({ kind: 'signedOut', step: 'terms', inviteFailed: false })
})
