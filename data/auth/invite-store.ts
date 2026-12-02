import type { SecretStore } from './session-store'

export const INVITE_SECRET = 'invite'

export type InviteStore = {
  load: () => string | null
  save: (code: string) => void
  clear: () => void
}

export const createInviteStore = (store: SecretStore): InviteStore => ({
  load: () => store.get(INVITE_SECRET) || null,
  save: (code) => store.set(INVITE_SECRET, code),
  clear: () => store.forget(INVITE_SECRET),
})
