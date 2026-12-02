import type { BotAccessStatus } from './bot-access'

// What the login gate shows. kind picks the gate (login, waiting list, tabs); step says which login screen is owed.
export type Access = {
  kind: 'signedOut' | 'waiting' | 'admitted'
  // signedOut: 'phone' with no session, 'terms' with a session that still owes consent. Otherwise ''.
  step: 'phone' | 'terms' | ''
  // A saved invite link was refused, so the waiting screen says so.
  inviteFailed: boolean
}

export const needsPhone = (): Access => ({ kind: 'signedOut', step: 'phone', inviteFailed: false })

export const needsConsent = (): Access => ({ kind: 'signedOut', step: 'terms', inviteFailed: false })

export const accessOf = (status: BotAccessStatus, inviteFailed = false): Access => ({
  kind: status === 'ADMITTED' ? 'admitted' : 'waiting',
  step: '',
  inviteFailed,
})
