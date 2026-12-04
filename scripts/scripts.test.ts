import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { parseData } from '../domain/chat'
import { pinnedCommit, withLock } from './exact-checkout'
import { ANSWER, turnFrames } from './gate/stream-proxy'
import { RUSTUP_HINT, rustupEnv } from './lib/rustup'

test('the pinned Exact commit is read from the generated launcher', () => {
  expect(pinnedCommit(`const seed = "../exact";\nconst commit = "${'a'.repeat(40)}";\n`)).toBe('a'.repeat(40))
  expect(() => pinnedCommit('const commit = "main";')).toThrow()
})

test('the install lock is released after work and taken over from a dead holder', () => {
  const lock = join(mkdtempSync(join(tmpdir(), 'exact-lock-')), '.lock')
  expect(withLock(lock, () => 'first')).toBe('first')
  mkdirSync(lock)
  writeFileSync(join(lock, 'pid'), '999999')
  expect(withLock(lock, () => 'after a crash')).toBe('after a crash')
  expect(() =>
    withLock(lock, () => {
      throw new Error('boom')
    }),
  ).toThrow('boom')
  expect(withLock(lock, () => 'released on error')).toBe('released on error')
})

test('a bare bun install without the Exact checkout stops with the setup hint', () => {
  const dir = mkdtempSync(join(tmpdir(), 'no-checkout-'))
  mkdirSync(join(dir, 'scripts/lib'), { recursive: true })
  copyFileSync(join(import.meta.dir, 'exact-checkout.ts'), join(dir, 'scripts/exact-checkout.ts'))
  copyFileSync(join(import.meta.dir, 'lib/rustup.ts'), join(dir, 'scripts/lib/rustup.ts'))
  const result = spawnSync(process.execPath, ['scripts/exact-checkout.ts', 'check'], { cwd: dir, encoding: 'utf8' })
  expect(result.status).toBe(1)
  expect(result.stderr).toContain('bun run setup')
})

test('the gate proxy frames a turn as push-be does: the chat parser reads every frame and the tokens join back to the answer', () => {
  const frames = turnFrames('t1', ANSWER, 3)
  const events = frames.map((f) => parseData(JSON.stringify(f)))
  expect(events.map((e) => e?.type)).toEqual(['status', 'status', ...Array(Math.ceil(ANSWER.length / 3)).fill('token'), 'done'])
  expect(events.flatMap((e) => (e?.type === 'token' ? [e.text] : [])).join('')).toBe(ANSWER)
  expect(frames.map((f) => f.seq)).toEqual(frames.map((_, i) => 1000 + i))
})

test("rustup's cargo goes first on PATH, ahead of a Homebrew cargo, in either PATH order", () => {
  const has = new Set(['/h/.cargo/bin/rustup', '/h/.cargo/bin/cargo', '/opt/homebrew/bin/cargo'])
  const exists = (file: string) => has.has(file)
  for (const path of ['/opt/homebrew/bin:/h/.cargo/bin:/usr/bin', '/h/.cargo/bin:/opt/homebrew/bin:/usr/bin', '/opt/homebrew/bin:/usr/bin']) {
    expect(rustupEnv({ HOME: '/h', PATH: path }, exists, () => true).PATH?.split(':')).toEqual([
      '/h/.cargo/bin',
      ...path.split(':').filter((dir) => dir !== '/h/.cargo/bin'),
    ])
  }
  expect(rustupEnv({ HOME: '/x', CARGO_HOME: '/h/.cargo', PATH: '/usr/bin' }, exists, () => true).PATH).toBe('/h/.cargo/bin:/usr/bin')
})

test('without rustup the build stops with the install hint instead of a nightly error', () => {
  expect(() =>
    rustupEnv(
      { HOME: '/h', PATH: '/opt/homebrew/bin' },
      (file) => file === '/opt/homebrew/bin/cargo',
      () => true,
    ),
  ).toThrow(RUSTUP_HINT)
})

test("a rustup next to a different cargo (Homebrew) is not taken for rustup's proxy", () => {
  const exists = () => true
  expect(() => rustupEnv({ HOME: '/h', PATH: '/opt/homebrew/bin' }, exists, () => false)).toThrow(RUSTUP_HINT)
})
