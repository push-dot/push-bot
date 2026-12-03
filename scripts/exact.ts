#!/usr/bin/env bun
// `bun scripts/exact.ts <args>` is `bun exact.mjs <args>` with rustup's cargo first on PATH (see lib/rustup.ts) and a
// server for development builds (see lib/api-origin.ts).
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { originEnv } from './lib/api-origin'
import { rustupEnv } from './lib/rustup'

if (import.meta.main) {
  try {
    const root = resolve(import.meta.dir, '..')
    const args = process.argv.slice(2)
    const envFiles = ['.env.local', '.env']
      .map((f) => resolve(root, f))
      .filter(existsSync)
      .map((f) => readFileSync(f, 'utf8'))
    const result = spawnSync(process.execPath, ['exact.mjs', ...args], { cwd: root, stdio: 'inherit', env: originEnv(args, rustupEnv(), envFiles) })
    process.exit(result.status ?? 1)
  } catch (error) {
    console.error((error as Error).message)
    process.exit(1)
  }
}
