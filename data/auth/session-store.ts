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
  onSignInOrOut: (listener: () => void) => () => void
}

export const createSessionStore = (store: SecretStore): SessionStore => {
  const listeners = new Set<() => void>()
  const load = () => parseSession(store.get(SESSION_SECRET))
  const notify = () => {
    for (const listener of listeners) listener()
  }
  return {
    load,
    save: (session) => {
      const signingIn = load() === null
      store.set(SESSION_SECRET, JSON.stringify(session))
      if (signingIn) notify()
    },
    clear: () => {
      const signingOut = load() !== null
      store.forget(SESSION_SECRET)
      if (signingOut) notify()
    },
    onSignInOrOut: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}
