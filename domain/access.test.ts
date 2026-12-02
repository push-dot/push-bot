import { expect, test } from 'bun:test'
import { accessOf } from './access'

const session = { accessToken: 'a', refreshToken: 'r', accessExpiresAt: 1 }

test('no session is signed out whatever the admission says; a session follows its admission', () => {
  expect(accessOf(null, 'admitted')).toEqual({ kind: 'signedOut' })
  expect(accessOf(session, 'waiting')).toEqual({ kind: 'waiting' })
  expect(accessOf(session, 'admitted')).toEqual({ kind: 'admitted' })
})
