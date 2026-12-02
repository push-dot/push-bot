import type { Session } from './session'

export type Admission = 'waiting' | 'admitted'

export type Access = { kind: 'signedOut' } | { kind: 'waiting' } | { kind: 'admitted' }

export const accessOf = (session: Session | null, admission: Admission): Access => (session === null ? { kind: 'signedOut' } : { kind: admission })
