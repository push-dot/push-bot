import type { SecretStore } from '../data/auth/session-store'

export const memoryStore = (initial: Record<string, string> = {}): SecretStore & { values: Map<string, string> } => {
  const values = new Map(Object.entries(initial))
  return {
    values,
    get: (name) => values.get(name) ?? null,
    set: (name, value) => void values.set(name, value),
    forget: (name) => void values.delete(name),
  }
}

export type Call = { url: string; method: string; headers: Record<string, string>; body: unknown }

export type Route = (call: Call) => Response | Promise<Response>

export const json = (status: number, body: unknown) =>
  new Response(body === undefined ? null : JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

export const fakeServer = (route: Route) => {
  const calls: Call[] = []
  const fetch = async (url: string, init: RequestInit) => {
    const call = {
      url,
      method: init.method ?? 'GET',
      headers: (init.headers ?? {}) as Record<string, string>,
      body: typeof init.body === 'string' ? JSON.parse(init.body) : undefined,
    }
    calls.push(call)
    return route(call)
  }
  return { calls, fetch }
}
