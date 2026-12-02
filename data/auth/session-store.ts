import { parseSession, type Session } from '../../domain/session'

export const SESSION_SECRET = 'session'

export type SecretStore = {
  get(name: string): string | null
  set(name: string, value: string): void
  forget(name: string): void
}

export type SessionStore = {
  load: () => Session | null
  save: (session: Session) => void
  clear: () => void
}

export const createSessionStore = (store: SecretStore): SessionStore => ({
  load: () => parseSession(store.get(SESSION_SECRET)),
  save: (session) => store.set(SESSION_SECRET, JSON.stringify(session)),
  clear: () => store.forget(SESSION_SECRET),
})
