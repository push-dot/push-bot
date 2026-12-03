// push-be's hosts: data/runtime picks one (PUSH_BOT_API_ORIGIN, staging by default; Exact needs its default as a literal,
// so domain/a2ui/view.test.ts checks the two agree), and A2UI media loads only from them.
export const PUSH_BE_ORIGINS = { production: 'https://push-be.youngjoon568.workers.dev', staging: 'https://push-be-staging.youngjoon568.workers.dev' } as const

export const REFRESH_LEEWAY_MS = 60_000

export const HTTP_NO_CONTENT = 204

export const HTTP_UNAUTHORIZED = 401

export const INVALID_RESPONSE = 'INVALID_RESPONSE'
export const HTTP_ACCEPTED = 202
