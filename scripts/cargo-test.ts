import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { rustupEnv } from './lib/rustup'

const root = resolve(import.meta.dir, '..')
const data = resolve(root, 'data')

const run = (command: string, args: string[], cwd: string) => spawnSync(command, args, { cwd, stdio: 'inherit', env: rustupEnv() }).status ?? 1

if (import.meta.main) {
  try {
    const steps: [string, string[], string][] = [
      [process.execPath, ['exact.mjs', 'lock'], root],
      ['cargo', ['fmt', '--check'], data],
      ['cargo', ['test'], data],
    ]
    process.exit(steps.reduce((status, [command, args, cwd]) => status || run(command, args, cwd), 0))
  } catch (error) {
    console.error((error as Error).message)
    process.exit(1)
  }
}
