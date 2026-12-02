#!/usr/bin/env bun
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const APP = resolve(import.meta.dir, '..')
const REPO = 'https://github.com/expo/exact.git'
const CHECKOUT = resolve(process.env.EXACT_HOME ?? join(homedir(), '.cache/push-bot/exact'))

const run = (command: string, args: string[], cwd: string, env: Record<string, string> = {}) => {
  console.log(`$ ${command} ${args.join(' ')}`)
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', env: { ...process.env, ...env } })
  if (result.status !== 0) process.exit(result.status ?? 1)
}

const git = (...args: string[]) => run('git', args, CHECKOUT)

const readOut = (args: string[]) => spawnSync('git', args, { cwd: CHECKOUT, encoding: 'utf8' }).stdout.trim()

export const pinnedCommit = (launcher: string) => {
  const match = launcher.match(/^const commit = "([0-9a-f]{40})";$/m)
  if (!match?.[1]) throw new Error('exact.mjs records no Exact commit')
  return match[1]
}

const ensureClone = () => {
  if (!existsSync(join(CHECKOUT, '.git'))) run('git', ['clone', REPO, CHECKOUT], APP)
  git('fetch', '--quiet', 'origin')
}

const link = () => run(process.execPath, ['exact.mjs', '--help'], APP, { EXACT: CHECKOUT })

const install = () => {
  const commit = pinnedCommit(readFileSync(join(APP, 'exact.mjs'), 'utf8'))
  ensureClone()
  git('checkout', '--quiet', '--detach', commit)
  if (!process.argv.includes('--no-setup')) run(process.execPath, ['scripts/exact.mjs', 'setup', '--platform', 'web'], CHECKOUT)
  link()
  console.log(`Exact ${commit} at ${CHECKOUT}, linked as .exact/checkout`)
}

const bump = (target = 'origin/main') => {
  ensureClone()
  git('checkout', '--quiet', '--detach', target)
  const commit = readOut(['rev-parse', 'HEAD'])
  link()
  run(process.execPath, ['exact.mjs', 'update'], APP, { EXACT: CHECKOUT })
  run(process.execPath, ['exact.mjs', 'contract', 'migrate', 'app.contract'], APP, { EXACT: CHECKOUT })
  console.log(`\nexact.mjs now pins ${commit}. Next, in one PR of its own:`)
  console.log('  bun exact.mjs contract build app.contract --json --errors-only')
  console.log('  bun exact.mjs test web && bun run check')
  console.log('  record why this commit in README "Exact 고정 커밋"')
}

if (import.meta.main) {
  const [verb, arg] = process.argv.slice(2)
  if (verb === 'install') install()
  else if (verb === 'bump') bump(arg)
  else {
    console.log('usage: bun scripts/exact-checkout.ts install [--no-setup] | bump [<commit>|origin/main]')
    process.exit(verb ? 1 : 0)
  }
}
