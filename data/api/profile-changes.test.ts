import { expect, test } from 'bun:test'
import { fakeServer, json, memoryStore } from '../../tests/fakes'
import { SESSION_SECRET } from '../auth/session-store'
import { createServices } from '../services'
import { changeState, undoChange } from './profile-changes'

const setup = (route: Parameters<typeof fakeServer>[0]) => {
  const server = fakeServer(route)
  const store = memoryStore({ [SESSION_SECRET]: JSON.stringify({ accessToken: 't', refreshToken: 'r', accessExpiresAt: Date.now() + 600_000 }) })
  return { ...server, api: createServices({ store, baseUrl: 'https://api.test/api/v1', fetch: server.fetch, now: () => Date.now() }).api }
}

const change = (undone: boolean) => json(200, { data: { id: 'c1', fields: ['headline'], undone, createdAt: '2026-12-01T00:00:00Z' } })

test('a change reads open, done or gone', async () => {
  expect(await changeState(setup(() => change(false)).api, 'c1')).toBe('open')
  expect(await changeState(setup(() => change(true)).api, 'c1')).toBe('done')
  expect(await changeState(setup(() => json(404, { error: { code: 'NOT_FOUND', message: 'x' } })).api, 'c1')).toBe('gone')
})

test('undo posts once; a 409 reads the state again; another failure keeps the button', async () => {
  const ok = setup(() => json(200, { data: { userId: 'u' } }))
  expect(await undoChange(ok.api, 'c1')).toEqual({ state: 'done', failed: false })
  expect(ok.calls.map((c) => `${c.method} ${c.url}`)).toEqual(['POST https://api.test/api/v1/me/profile/changes/c1/undo'])
  const conflict = setup(({ method }) => (method === 'POST' ? json(409, { error: { code: 'CONFLICT', message: 'x' } }) : change(true)))
  expect(await undoChange(conflict.api, 'c1')).toEqual({ state: 'done', failed: false })
  expect(await undoChange(setup(() => json(500, { error: { code: 'X', message: 'x' } })).api, 'c1')).toEqual({ state: 'open', failed: true })
})
