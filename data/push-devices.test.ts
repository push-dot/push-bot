import { describe, expect, test } from 'bun:test'
import { fakeServer, json, memoryStore, type Route } from '../tests/fakes'
import { SESSION_SECRET } from './auth/session-store'
import { PUSH_TOKEN_SECRET } from './push-devices'
import { createServices } from './services'

const BASE = 'https://api.test/api/v1'
const NOW = 1_000_000
const SESSION = JSON.stringify({ accessToken: 'a', refreshToken: 'r', accessExpiresAt: NOW + 600_000 })
const apple = (deviceToken: string) => ({ apple: { deviceToken, appId: 'app.push.bot', installationId: 'i1' }, android: null })

const answer =
  (status: number): Route =>
  ({ method }) =>
    json(method === 'DELETE' ? 204 : status, method === 'DELETE' ? undefined : { data: {} })

const setup = (secrets: Record<string, string> = {}, status = 201, route: Route = answer(status), exchanging: Promise<void> = Promise.resolve()) => {
  const store = memoryStore({ [SESSION_SECRET]: SESSION, ...secrets })
  const server = fakeServer(route)
  const exchanged: string[] = []
  const { push } = createServices({
    store,
    baseUrl: BASE,
    fetch: server.fetch,
    now: () => NOW,
    exchangePush: async (s) => {
      await exchanging
      exchanged.push(s.apple?.deviceToken ?? '')
      return `ExponentPushToken[${s.apple?.deviceToken}]`
    },
  })
  const paths = () => server.calls.map((c) => `${c.method} ${c.url.replace(BASE, '')}`)
  return { push, store, calls: server.calls, paths, exchanged }
}

describe('push devices', () => {
  test('registers the Expo token of the APNs subscription as a push-bot iOS device and keeps it', async () => {
    const { push, store, calls, exchanged } = setup()
    expect(await push.register(apple('aa'))).toEqual({ token: 'ExponentPushToken[aa]' })
    expect(exchanged).toEqual(['aa'])
    expect(calls.map((c) => [c.method, c.url, c.body])).toEqual([
      ['POST', `${BASE}/me/devices`, { token: 'ExponentPushToken[aa]', platform: 'ios', app: 'push-bot' }],
    ])
    expect(store.get(PUSH_TOKEN_SECRET)).toBe('ExponentPushToken[aa]')
  })

  test('no subscription registers nothing', async () => {
    const { push, calls } = setup()
    expect(await push.register(null)).toEqual({ token: '' })
    expect(await push.register({ apple: null, android: null })).toEqual({ token: '' })
    expect(calls).toHaveLength(0)
  })

  test('a rotated token removes the old row before registering the new one', async () => {
    const { push, paths, store } = setup({ [PUSH_TOKEN_SECRET]: 'ExponentPushToken[old]' })
    await push.register(apple('new'))
    expect(paths()).toEqual(['DELETE /me/devices/ExponentPushToken%5Bold%5D', 'POST /me/devices'])
    expect(store.get(PUSH_TOKEN_SECRET)).toBe('ExponentPushToken[new]')
  })

  test('the same token registers again without removing itself', async () => {
    const { push, paths } = setup({ [PUSH_TOKEN_SECRET]: 'ExponentPushToken[aa]' })
    await push.register(apple('aa'))
    expect(paths()).toEqual(['POST /me/devices'])
  })

  test('a refused registration keeps no token, so logout sends none', async () => {
    const { push, store } = setup({}, 422)
    await expect(push.register(apple('aa'))).rejects.toThrow()
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
    expect(await push.release()).toBeNull()
  })

  test('release removes the device and answers its token once', async () => {
    const { push, paths } = setup({ [PUSH_TOKEN_SECRET]: 'tok' })
    expect(await push.release()).toBe('tok')
    expect(await push.release()).toBeNull()
    expect(paths()).toEqual(['DELETE /me/devices/tok'])
  })

  test('a logout during a registration waits for it, then removes the row it posted and names its token', async () => {
    let land = () => {}
    const posted = new Promise<void>((resolve) => {
      land = resolve
    })
    const { push, store, paths } = setup({}, 201, async (call) => {
      if (call.method === 'POST') await posted
      return answer(201)(call)
    })
    const registered = push.register(apple('aa'))
    const released = push.release()
    land()
    expect(await registered).toEqual({ token: 'ExponentPushToken[aa]' })
    expect(await released).toBe('ExponentPushToken[aa]')
    expect(paths()).toEqual(['POST /me/devices', 'DELETE /me/devices/ExponentPushToken%5Baa%5D'])
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('two registrations at once run in turn, so a rotated token removes the row the first one posted', async () => {
    const { push, store, paths } = setup({ [PUSH_TOKEN_SECRET]: 'ExponentPushToken[old]' })
    await Promise.all([push.register(apple('aa')), push.register(apple('bb'))])
    expect(paths()).toEqual([
      'DELETE /me/devices/ExponentPushToken%5Bold%5D',
      'POST /me/devices',
      'DELETE /me/devices/ExponentPushToken%5Baa%5D',
      'POST /me/devices',
    ])
    expect(store.get(PUSH_TOKEN_SECRET)).toBe('ExponentPushToken[bb]')
  })

  test('a failed registration does not hold up the logout after it', async () => {
    const { push } = setup({ [PUSH_TOKEN_SECRET]: 'tok' }, 422)
    const registered = push.register(apple('aa'))
    const released = push.release()
    await expect(registered).rejects.toThrow()
    expect(await released).toBe('tok')
  })

  test('a logout does not wait past its timeout for an Expo exchange that hangs, and that registration posts nothing after it', async () => {
    let answer = () => {}
    const exchanging = new Promise<void>((resolve) => {
      answer = resolve
    })
    const { push, store, paths } = setup({}, 201, undefined, exchanging)
    const registered = push.register(apple('aa'))
    expect(await push.release(10)).toBeNull()
    answer()
    expect(await registered).toEqual({ token: '' })
    expect(paths()).toEqual([])
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  // A POST the fake server holds until `land`; `reached` resolves once the registration has sent it.
  const heldPost = () => {
    let land = () => {}
    let reach = () => {}
    const posted = new Promise<void>((resolve) => {
      land = resolve
    })
    const reached = new Promise<void>((resolve) => {
      reach = resolve
    })
    const route: Route = async (call) => {
      if (call.method === 'POST') {
        reach()
        await posted
      }
      return answer(201)(call)
    }
    return { route, land, reached }
  }

  test('an account delete during the Expo exchange posts no row and keeps no token', async () => {
    let answer = () => {}
    const exchanging = new Promise<void>((resolve) => {
      answer = resolve
    })
    const { push, store, paths } = setup({}, 201, undefined, exchanging)
    const registered = push.register(apple('aa'))
    push.forget()
    answer()
    expect(await registered).toEqual({ token: '' })
    expect(paths()).toEqual([])
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('an account delete while the device POST is out keeps no token for the next account', async () => {
    const held = heldPost()
    const { push, store } = setup({}, 201, held.route)
    const registered = push.register(apple('aa'))
    await held.reached
    push.forget()
    held.land()
    expect(await registered).toEqual({ token: '' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })

  test('a logout that stops waiting on a device POST deletes that token and names it to auth/logout', async () => {
    const held = heldPost()
    const { push, store, paths } = setup({}, 201, held.route)
    const registered = push.register(apple('aa'))
    await held.reached
    expect(await push.release(10)).toBe('ExponentPushToken[aa]')
    expect(paths()).toEqual(['POST /me/devices', 'DELETE /me/devices/ExponentPushToken%5Baa%5D'])
    held.land()
    expect(await registered).toEqual({ token: '' })
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
    expect(await push.release(10)).toBeNull()
  })

  test('a logout that stops waiting on the old row DELETE of a rotation posts no new row after it', async () => {
    let land = () => {}
    const deleted = new Promise<void>((resolve) => {
      land = resolve
    })
    const { push, store, paths } = setup({ [PUSH_TOKEN_SECRET]: 'ExponentPushToken[old]' }, 201, async (call) => {
      if (call.method === 'DELETE' && call.url.includes('old') && paths().length === 1) await deleted
      return answer(201)(call)
    })
    const registered = push.register(apple('new'))
    await Bun.sleep(0)
    expect(await push.release(10)).toBe('ExponentPushToken[old]')
    land()
    expect(await registered).toEqual({ token: '' })
    expect(paths()).toEqual(['DELETE /me/devices/ExponentPushToken%5Bold%5D', 'DELETE /me/devices/ExponentPushToken%5Bold%5D'])
    expect(store.get(PUSH_TOKEN_SECRET)).toBeNull()
  })
})
