#!/usr/bin/env bun
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { rustupEnv } from './lib/rustup'

const APP = resolve(import.meta.dir, '..')
const REPO = process.env.EXACT_REPO ?? 'https://github.com/expo/exact.git'
const ROOT = resolve(process.env.EXACT_HOME ?? join(homedir(), '.cache/push-bot/exact'))
const MIRROR = join(ROOT, 'mirror.git')
const LOCK = join(ROOT, '.lock')
const READY = '.push-bot-ready'
const LOCK_WAIT_MS = 500
const STALE_LOCK_MS = 60 * 60 * 1000

const run = (command: string, args: string[], cwd: string, env: Record<string, string> = {}) => {
  console.log(`$ ${command} ${args.join(' ')}`)
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', env: { ...rustupEnv(), ...env } })
  if (result.status !== 0) throw new Error(`${command} ${args.join(' ')} exited ${result.status}`)
}

const gitOut = (cwd: string, ...args: string[]) => spawnSync('git', args, { cwd, encoding: 'utf8' }).stdout.trim()

export const pinnedCommit = (launcher: string) => {
  const match = launcher.match(/^const commit = "([0-9a-f]{40})";$/m)
  if (!match?.[1]) throw new Error('exact.mjs records no Exact commit')
  return match[1]
}

export const checkoutDir = (root: string, commit: string) => join(root, commit)

export const isReady = (dir: string, commit: string) =>
  existsSync(join(dir, READY)) && readFileSync(join(dir, READY), 'utf8').trim() === commit && gitOut(dir, 'rev-parse', 'HEAD') === commit

const isAlive = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

const isStale = (lock: string) => {
  try {
    const pid = Number(readFileSync(join(lock, 'pid'), 'utf8'))
    return !isAlive(pid) || Date.now() - statSync(lock).mtimeMs > STALE_LOCK_MS
  } catch {
    return Date.now() - statSync(lock).mtimeMs > LOCK_WAIT_MS * 20
  }
}

export const withLock = <T>(lock: string, work: () => T): T => {
  mkdirSync(resolve(lock, '..'), { recursive: true })
  for (;;) {
    try {
      mkdirSync(lock)
      break
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error
      if (isStale(lock)) rmSync(lock, { recursive: true, force: true })
      else Bun.sleepSync(LOCK_WAIT_MS)
    }
  }
  writeFileSync(join(lock, 'pid'), String(process.pid))
  try {
    return work()
  } finally {
    rmSync(lock, { recursive: true, force: true })
  }
}

const fetchMirror = () => {
  if (!existsSync(MIRROR)) run('git', ['clone', '--quiet', '--mirror', REPO, MIRROR], ROOT)
  else run('git', ['fetch', '--quiet', '--prune', 'origin'], MIRROR)
}

const resolveCommit = (target: string) => {
  const commit = gitOut(MIRROR, 'rev-parse', '--verify', `${target.replace(/^origin\//, '')}^{commit}`)
  if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error(`no Exact commit ${target}`)
  return commit
}

const build = (commit: string, setup: boolean) => {
  const dir = checkoutDir(ROOT, commit)
  if (isReady(dir, commit)) return dir
  if (!gitOut(MIRROR, 'cat-file', '-t', commit)) fetchMirror()
  const staging = `${dir}.partial`
  rmSync(staging, { recursive: true, force: true })
  run('git', ['clone', '--quiet', '--no-checkout', MIRROR, staging], ROOT)
  run('git', ['remote', 'set-url', 'origin', REPO], staging)
  run('git', ['checkout', '--quiet', '--detach', commit], staging)
  rmSync(dir, { recursive: true, force: true })
  renameSync(staging, dir)
  if (setup) run(process.execPath, ['scripts/exact.mjs', 'setup', '--platform', 'web'], dir)
  writeFileSync(join(dir, READY), `${commit}\n`)
  return dir
}

const ensure = (commit: string, setup: boolean) => {
  const dir = checkoutDir(ROOT, commit)
  if (isReady(dir, commit)) return dir
  return withLock(LOCK, () => {
    if (!existsSync(MIRROR)) fetchMirror()
    return build(commit, setup)
  })
}

const link = (dir: string, commit: string) => {
  if (!isReady(dir, commit)) throw new Error(`${dir} is not Exact ${commit}`)
  run(process.execPath, ['exact.mjs', '--help'], APP, { EXACT: dir })
}

const install = (setup: boolean) => {
  const commit = pinnedCommit(readFileSync(join(APP, 'exact.mjs'), 'utf8'))
  const dir = ensure(commit, setup)
  link(dir, commit)
  console.log(`Exact ${commit} at ${dir}, linked as .exact/checkout`)
}

const CLIPBOARD = join(APP, '.exact/checkout/packages/clipboard')

export const SETUP_HINT =
  'The Exact checkout is missing, and package.json links @exact/clipboard from it. Run `bun run setup` (checkout, then bun install) instead of a bare `bun install`.'

// package.json "preinstall" and the smoke scripts call this, so a bare `bun install` fails with the fix named.
export const requireCheckout = () => {
  if (existsSync(CLIPBOARD)) return
  console.error(SETUP_HINT)
  process.exit(1)
}

// One command, right order. Extra args go to bun install (CI passes --frozen-lockfile).
const setupAll = (setup: boolean, installArgs: string[]) => {
  install(setup)
  run(process.execPath, ['install', ...installArgs], APP)
}

const bump = (target: string, setup: boolean) => {
  const commit = withLock(LOCK, () => {
    fetchMirror()
    return resolveCommit(target)
  })
  const dir = ensure(commit, setup)
  link(dir, commit)
  run(process.execPath, ['exact.mjs', 'update'], APP, { EXACT: dir })
  run(process.execPath, ['exact.mjs', 'contract', 'migrate', 'app.contract'], APP, { EXACT: dir })
  if (pinnedCommit(readFileSync(join(APP, 'exact.mjs'), 'utf8')) !== commit) throw new Error(`exact.mjs update did not pin ${commit}`)
  console.log(`\nexact.mjs now pins ${commit} (${dir}). Other worktrees keep their own pinned checkout. Next, in one PR of its own:`)
  console.log('  bun exact.mjs contract build app.contract --json --errors-only')
  console.log('  bun run test:web && bun run check')
  console.log('  record why this commit in README "Exact 고정 커밋"')
}

if (import.meta.main) {
  const [verb, arg] = process.argv.slice(2)
  const setup = !process.argv.includes('--no-setup')
  if (verb === 'install') install(setup)
  else if (verb === 'setup')
    setupAll(
      setup,
      process.argv.slice(3).filter((arg) => arg !== '--no-setup'),
    )
  else if (verb === 'check') requireCheckout()
  else if (verb === 'bump') bump(arg && !arg.startsWith('--') ? arg : 'origin/main', setup)
  else {
    console.log('usage: bun scripts/exact-checkout.ts install [--no-setup] | setup [bun install args] | check | bump [<commit>|origin/main] [--no-setup]')
    process.exit(verb ? 1 : 0)
  }
}
