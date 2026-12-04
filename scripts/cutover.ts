import { spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { appTsFiles } from './ts-zero'

const root = resolve(import.meta.dir, '..')
const at = (path: string) => resolve(root, path)

const CFG_SPLIT = /#\[cfg\(not\(push_bot_preview\)\)\]\npub const RUST_SOURCES: &\[&str\] = &\[[^\]]*\];\n/
const CFG_ALIAS = /#\[cfg\(push_bot_preview\)\]\npub const RUST_SOURCES: &\[&str\] = PREVIEW_SOURCES;\n/

/** lib.rs with the preview list promoted to the one RUST_SOURCES list. */
export const mergeSources = (lib: string): string => {
  if (!CFG_SPLIT.test(lib) || !CFG_ALIAS.test(lib)) throw new Error('data/src/lib.rs no longer has the cfg-split RUST_SOURCES / PREVIEW_SOURCES shape')
  return lib.replace(CFG_SPLIT, '').replace(CFG_ALIAS, '').replace('pub const PREVIEW_SOURCES', 'pub const RUST_SOURCES')
}

/** package.json with the TS-only scripts, their callers and the TS-only dependency removed. */
export const trimPackage = (text: string): string => {
  const pkg = JSON.parse(text)
  for (const name of ['typecheck', 'test', 'test:preview']) delete pkg.scripts[name]
  pkg.scripts.check = pkg.scripts.check.replace(' && bun run typecheck', '').replace(' && bun run test &&', ' &&')
  delete pkg.dependencies['es-hangul']
  return `${JSON.stringify(pkg, null, 2)}\n`
}

const MANUAL = [
  'data/build.rs: drop the push_bot_preview cfg, check-cfg and the PUSH_BOT_RUST_PREVIEW read; data/src/infra/constants.rs PREVIEW_SETTING and the preview_refusal that uses it',
  '.github/workflows/ci.yml: drop the `preview` job (test:preview); keep web and linux; make linux run the full list',
  'scripts/ (tooling, not counted by ts-zero): delete typecheck.ts and every script or scripts/*.test.ts that imports deleted TS (grep for imports of domain/ and data/)',
  'README.md: the RUST_SOURCES / app.ts paragraph (line ~39), the test table (bun test, typecheck), the repo tree',
  'docs/rust-cutover.md: mark 3c-6 done; docs/screens/*.md lines that name bun test or es-hangul',
  'biome.json / tsconfig.json: drop paths for deleted TS',
  'bun.lock: bun install after package.json changes',
]

const git = (...args: string[]) => spawnSync('git', args, { cwd: root, encoding: 'utf8' })

if (import.meta.main) {
  const write = process.argv.includes('--write')
  const files = appTsFiles().map(({ file }) => file)
  const rust = readFileSync(at('data/src/lib.rs'), 'utf8')
  const merged = mergeSources(rust)
  const names = (merged.match(/RUST_SOURCES: &\[&str\] = &\[([^\]]*)\]/)?.[1] ?? '').match(/"[A-Za-z0-9]+"/g) ?? []
  const renames = git('grep', '-l', 'PREVIEW_SOURCES', '--', 'data')
    .stdout.split('\n')
    .filter(Boolean)
    .filter((f) => f !== 'data/src/lib.rs')

  console.log(`RUST_SOURCES after merge: ${names.length} sources`)
  console.log(`rename PREVIEW_SOURCES -> RUST_SOURCES in: ${renames.join(', ') || 'nothing else'}`)
  console.log(`delete ${files.length} app TS files (bun scripts/ts-zero.ts --list for the list)`)
  console.log('package.json: remove scripts typecheck, test, test:preview; drop `typecheck` and `test` from check; remove es-hangul')
  console.log('\nby hand, in the same PR:')
  for (const [i, item] of MANUAL.entries()) console.log(`${i + 1}. ${item}`)

  if (!write) {
    console.log('\ndry run. --write applies the automatic part.')
    process.exit(0)
  }
  writeFileSync(at('data/src/lib.rs'), merged)
  for (const file of renames) writeFileSync(at(file), readFileSync(at(file), 'utf8').replaceAll('PREVIEW_SOURCES', 'RUST_SOURCES'))
  writeFileSync(at('package.json'), trimPackage(readFileSync(at('package.json'), 'utf8')))
  const removed = git('rm', '-q', '-f', '--ignore-unmatch', '--', ...files)
  if (removed.status !== 0) throw new Error(removed.stderr)
  console.log('\napplied. do the by-hand list, then bun scripts/ts-zero.ts --strict.')
}
