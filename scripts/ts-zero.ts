import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'

const root = resolve(import.meta.dir, '..')

export const APP_TS: [string, RegExp][] = [
  ['app.ts', /^app\.ts$/],
  ['data/', /^data\/.*\.ts$/],
  ['domain/', /^domain\/.*\.ts$/],
  ['screens/*/sources.ts', /^screens\/[^/]+\/sources\.ts$/],
  ['components/*/sources.ts', /^components\/[^/]+\/sources\.ts$/],
  ['tests/', /^tests\/.*\.ts$/],
  ['*.test.ts', /\.test\.ts$/],
]

/** scripts/ is tooling, not app code, so it is not counted. Tracked and new (not ignored) files that are app TypeScript, with the group that claims each one first. */
export const appTsFiles = (): { file: string; group: string }[] => {
  const listed = spawnSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).stdout.split('\n')
  return [...new Set(listed)].sort().flatMap((file) => {
    if (file.startsWith('scripts/')) return []
    const group = APP_TS.find(([, pattern]) => pattern.test(file))?.[0]
    return group ? [{ file, group }] : []
  })
}

if (import.meta.main) {
  const strict = process.argv.includes('--strict')
  const files = appTsFiles()
  const lines = await Promise.all(files.map(async ({ file }) => (await Bun.file(resolve(root, file)).text()).split('\n').length - 1))
  const total = lines.reduce((sum, n) => sum + n, 0)
  const groups = APP_TS.map(([name]) => {
    const own = files.flatMap((f, i) => (f.group === name ? [lines[i] ?? 0] : []))
    return `${name.padEnd(26)} ${String(own.length).padStart(4)} files ${String(own.reduce((s, n) => s + n, 0)).padStart(7)} lines`
  })
  if (process.argv.includes('--list')) for (const [i, { file }] of files.entries()) console.log(`${String(lines[i]).padStart(6)}  ${file}`)
  console.log(groups.join('\n'))
  console.log(`app TypeScript left: ${files.length} files, ${total} lines${strict ? '' : ' (report only; --strict fails when not 0)'}`)
  process.exit(strict && files.length > 0 ? 1 : 0)
}
