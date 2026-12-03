import { expect, test } from 'bun:test'
import { originEnv, STAGING_ORIGIN } from './api-origin'

test('a development build that names no server gets staging', () => {
  expect(originEnv(['test', 'web'], {}, []).PUSH_BOT_API_ORIGIN).toBe(STAGING_ORIGIN)
  expect(originEnv(['ios', '--run'], {}, ['OTHER=1']).PUSH_BOT_API_ORIGIN).toBe(STAGING_ORIGIN)
  expect(originEnv(['share'], {}, []).PUSH_BOT_API_ORIGIN).toBe(STAGING_ORIGIN)
})

test('a server named in the environment, .env.local or .env is left for Exact to read', () => {
  expect(originEnv(['ios', '--release'], { PUSH_BOT_API_ORIGIN: 'https://prod.test' }, []).PUSH_BOT_API_ORIGIN).toBe('https://prod.test')
  expect(originEnv(['deploy'], {}, ['A=1\nPUSH_BOT_API_ORIGIN=https://prod.test\n']).PUSH_BOT_API_ORIGIN).toBeUndefined()
})

test('a release build that names no server is refused, never sent to staging', () => {
  for (const args of [
    ['ios', '--device', '--release'],
    ['ios', '--archive'],
    ['android', '--bundle'],
    ['mac', '--appstore'],
    ['deploy', '--yes'],
    ['push'],
    ['release'],
  ]) {
    expect(() => originEnv(args, {}, ['PUSH_BOT_API_ORIGIN=\n'])).toThrow('PUSH_BOT_API_ORIGIN is not set')
  }
})

test('an empty value in .env does not borrow the next line, so the release build is refused', () => {
  expect(() => originEnv(['deploy'], {}, ['PUSH_BOT_API_ORIGIN=\nOTHER=1\n'])).toThrow('PUSH_BOT_API_ORIGIN is not set')
  expect(() => originEnv(['deploy'], {}, ['PUSH_BOT_API_ORIGIN= # later\n'])).toThrow('PUSH_BOT_API_ORIGIN is not set')
})

test('EXACT_UPDATE_TRUST=production makes any build a release build', () => {
  expect(() => originEnv(['ios', '--device'], { EXACT_UPDATE_TRUST: 'production' }, [])).toThrow('PUSH_BOT_API_ORIGIN is not set')
  expect(originEnv(['ios', '--device'], { EXACT_UPDATE_TRUST: 'development' }, []).PUSH_BOT_API_ORIGIN).toBe(STAGING_ORIGIN)
})
