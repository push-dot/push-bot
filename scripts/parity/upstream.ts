// The push-fe reads the parity check needs. It is deleted with scripts/parity in 3c-6; the sync scripts moved to xtask.
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

export const PUSH_FE = resolve(process.env.PUSH_FE ?? '../push-fe')
export const PUSH_FE_REF = process.env.PUSH_FE_REF ?? 'origin/develop'

const gitIn = (dir: string, ...args: string[]) => {
  const run = spawnSync('git', ['-C', dir, ...args], { encoding: 'utf8' })
  if (run.status !== 0) throw new Error(`git ${args.join(' ')} failed in ${dir}: ${run.stderr.trim()}`)
  return run.stdout
}

export const pushFe = (...args: string[]) => gitIn(PUSH_FE, ...args)

export const showPushFe = (path: string) => pushFe('show', `${PUSH_FE_REF}:${path}`)

export const submoduleCommit = (path: string) => {
  const [, , sha] = pushFe('ls-tree', PUSH_FE_REF, path).trim().split(/\s+/)
  if (!sha) throw new Error(`${path} is not a submodule at push-fe ${PUSH_FE_REF}`)
  return sha
}

export const showSubmodule = (path: string, file: string) => gitIn(resolve(PUSH_FE, path), 'show', `${submoduleCommit(path)}:${file}`)

const DESIGN_TOKENS = 'packages/design-system/src/tokens.ts'

type Mode = Record<string, string>
type Type = { fontSize: number; lineHeight: number; fontWeight: number; letterSpacing: number }
export type DesignTokens = {
  colors: { light: Mode; dark: Mode }
  typography: Record<string, Type>
  largeText?: Record<string, { fontSize: number; lineHeight: number }>
  spacing?: Record<string, number>
  radius: Record<string, number>
  shadows?: { light: Mode; dark: Mode }
  tile?: Mode
  glow?: Mode
  photo?: Mode
  toast?: Mode
}

export const loadDesignTokens = async (): Promise<DesignTokens> => {
  const dir = mkdtempSync(join(tmpdir(), 'push-tokens-'))
  try {
    const file = join(dir, 'tokens.ts')
    writeFileSync(file, showPushFe(DESIGN_TOKENS))
    return (await import(file)) as DesignTokens
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
