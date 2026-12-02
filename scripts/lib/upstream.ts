import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

export const PUSH_FE = resolve(process.env.PUSH_FE ?? '../push-fe')
export const PUSH_FE_REF = process.env.PUSH_FE_REF ?? 'origin/develop'

const gitIn = (dir: string, ...args: string[]) => {
  const run = spawnSync('git', ['-C', dir, ...args], { encoding: 'utf8' })
  if (run.status !== 0) throw new Error(`git ${args.join(' ')} failed in ${dir}: ${run.stderr.trim()}`)
  return run.stdout
}

export const pushFe = (...args: string[]) => gitIn(PUSH_FE, ...args)

export const showPushFe = (path: string) => pushFe('show', `${PUSH_FE_REF}:${path}`)

export const pushFeCommit = () => pushFe('rev-parse', PUSH_FE_REF).trim()

export const submoduleCommit = (path: string) => {
  const [, , sha] = pushFe('ls-tree', PUSH_FE_REF, path).trim().split(/\s+/)
  if (!sha) throw new Error(`${path} is not a submodule at push-fe ${PUSH_FE_REF}`)
  return sha
}

export const showSubmodule = (path: string, file: string) => gitIn(resolve(PUSH_FE, path), 'show', `${submoduleCommit(path)}:${file}`)

export type Output = { target: string; header: string; body: string }

const withoutHeader = (text: string, header: string) => {
  const lines = header.split('\n').length - 1
  return text.split('\n').slice(lines).join('\n')
}

export const writeOrCheck = (outputs: Output[]) => {
  const write = process.argv.includes('--write')
  let drift = 0
  for (const { target, header, body } of outputs) {
    if (write) {
      writeFileSync(target, header + body)
      console.log(`wrote    ${target}`)
      continue
    }
    const current = existsSync(target) ? withoutHeader(readFileSync(target, 'utf8'), header) : null
    if (current === body) console.log(`in sync  ${target}`)
    else {
      drift += 1
      console.log(`drifted  ${target}: push-fe ${PUSH_FE_REF} differs; run with --write and review the diff`)
    }
  }
  process.exit(drift ? 1 : 0)
}
