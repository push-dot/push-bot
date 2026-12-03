#!/usr/bin/env bun
// `bun scripts/exact.ts <args>` is `bun exact.mjs <args>` with rustup's cargo first on PATH (see lib/rustup.ts).
import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { rustupEnv } from './lib/rustup'

if (import.meta.main) {
  try {
    const result = spawnSync(process.execPath, ['exact.mjs', ...process.argv.slice(2)], {
      cwd: resolve(import.meta.dir, '..'),
      stdio: 'inherit',
      env: rustupEnv(),
    })
    process.exit(result.status ?? 1)
  } catch (error) {
    console.error((error as Error).message)
    process.exit(1)
  }
}
