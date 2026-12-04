import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'

const root = resolve(import.meta.dir, '..')

const SOURCE = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/

export const GROUPS: [string, RegExp][] = [
  ['app.ts', /^app\.ts$/],
  ['data/', /^data\//],
  ['domain/', /^domain\//],
  ['tests/', /^tests\//],
  ['screens/, components/', /^(screens|components)\//],
  ['scripts/', /^scripts\//],
  ['other', /./],
]

// exact.mjs is Exact's generated launcher and docs/ holds Exact issue repros, neither is our code.
const COUNTED = (file: string) => SOURCE.test(file) && file !== 'exact.mjs' && !file.startsWith('docs/')

/** Tracked and new (not ignored) TypeScript or JavaScript files that still exist, each with the first group that claims it. */
export const tsFiles = (): { file: string; group: string }[] => {
  const listed = spawnSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).stdout.split('\n')
  return [...new Set(listed)]
    .filter((file) => COUNTED(file) && existsSync(resolve(root, file)))
    .sort()
    .map((file) => ({ file, group: GROUPS.find(([, pattern]) => pattern.test(file))?.[0] ?? 'other' }))
}

if (import.meta.main) {
  const strict = process.argv.includes('--strict')
  const files = tsFiles()
  const lines = await Promise.all(files.map(async ({ file }) => (await Bun.file(resolve(root, file)).text()).split('\n').length - 1))
  const total = lines.reduce((sum, n) => sum + n, 0)
  if (process.argv.includes('--list')) for (const [i, { file }] of files.entries()) console.log(`${String(lines[i]).padStart(6)}  ${file}`)
  for (const [name] of GROUPS) {
    const own = files.flatMap((f, i) => (f.group === name ? [lines[i] ?? 0] : []))
    console.log(`${name.padEnd(24)} ${String(own.length).padStart(4)} files ${String(own.reduce((s, n) => s + n, 0)).padStart(7)} lines`)
  }
  console.log(`TypeScript and JavaScript left: ${files.length} files, ${total} lines${strict ? '' : ' (report only; --strict fails when not 0)'}`)
  process.exit(strict && files.length > 0 ? 1 : 0)
}
