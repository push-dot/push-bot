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

/** Exact's app files in memory: what `storage.fs` holds, for the upload and download modules. */
export const memoryFs = (initial: Record<string, Uint8Array> = {}) => {
  const files = new Map(Object.entries(initial))
  const bytesOf = (path: string) => {
    const b = files.get(path)
    if (!b) throw new Error(`ENOENT ${path}`)
    return b
  }
  return {
    files,
    readFile: async (path: string) => bytesOf(path).slice().buffer as ArrayBuffer,
    writeFile: async (path: string, data: Uint8Array) => void files.set(path, new Uint8Array(data)),
    appendFile: async (path: string, data: Uint8Array) => {
      const prev = files.get(path) ?? new Uint8Array()
      const next = new Uint8Array(prev.length + data.length)
      next.set(prev)
      next.set(data, prev.length)
      files.set(path, next)
    },
    mkdir: async (_path: string) => undefined,
    rm: async (path: string) => void files.delete(path),
    readdir: async (path: string) => [
      ...new Set([...files.keys()].filter((f) => f.startsWith(`${path}/`)).map((f) => f.slice(path.length + 1).split('/')[0] ?? '')),
    ],
  }
}
