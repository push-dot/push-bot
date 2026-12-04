import { spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const root = resolve(import.meta.dir, '..')
const at = (path: string) => resolve(root, path)

const CFG_SPLIT = /#\[cfg\(not\(push_bot_preview\)\)\]\npub const RUST_SOURCES: &\[&str\] = &\[[^\]]*\];\n/
const CFG_ALIAS = /#\[cfg\(push_bot_preview\)\]\npub const RUST_SOURCES: &\[&str\] = PREVIEW_SOURCES;\n/

/** lib.rs with the preview list promoted to the one RUST_SOURCES list. */
export const mergeSources = (lib: string): string => {
  if (!CFG_SPLIT.test(lib) || !CFG_ALIAS.test(lib)) throw new Error('data/src/lib.rs no longer has the cfg-split RUST_SOURCES / PREVIEW_SOURCES shape')
  return lib.replace(CFG_SPLIT, '').replace(CFG_ALIAS, '').replace('pub const PREVIEW_SOURCES', 'pub const RUST_SOURCES')
}

export const rustSourceNames = (lib: string): string[] => (lib.match(/RUST_SOURCES: &\[&str\] = &\[([^\]]*)\]/)?.[1] ?? '').match(/[A-Za-z0-9]+/g) ?? []

/** The contract's sources that the Rust list does not answer. */
export const uncovered = (contract: string[], rust: string[]): string[] => contract.filter((name) => !rust.includes(name)).sort()

/** package.json with the TS-only scripts, their callers and the TS-only dependency removed, and ts-zero made strict. */
export const trimPackage = (text: string): string => {
  const pkg = JSON.parse(text)
  for (const name of ['typecheck', 'test', 'test:preview', 'contract:sync', 'parity']) delete pkg.scripts[name]
  pkg.scripts.check = pkg.scripts.check
    .replace(' && bun run typecheck', '')
    .replace(' && bun run test &&', ' &&')
    .replace('bun run xtask ts-zero', 'bun run xtask ts-zero --strict')
  delete pkg.dependencies['es-hangul']
  return `${JSON.stringify(pkg, null, 2)}\n`
}

/** What happens to each file in scripts/ (docs/rust-cutover.md, "scripts/의 TS"). `delete`: --write removes it. `port`: move it to Rust before 3c-6. */
export const SCRIPT_PLAN: Record<string, 'delete' | 'port'> = {
  'scripts/typecheck.ts': 'delete',
  'scripts/scripts.test.ts': 'delete',
  'scripts/sync-contract.ts': 'delete',
  'scripts/cutover.ts': 'delete',
  'scripts/cutover.test.ts': 'delete',
  'scripts/smoke/push-be-local.ts': 'delete',
  'scripts/smoke/smoke-local.ts': 'delete',
  'scripts/parity/capture.ts': 'delete',
  'scripts/parity/code.ts': 'delete',
  'scripts/parity/compare.ts': 'delete',
  'scripts/parity/fo.ts': 'delete',
  'scripts/parity/parity.test.ts': 'delete',
  'scripts/parity/pb.ts': 'delete',
  'scripts/parity/report.ts': 'delete',
  'scripts/parity/run.ts': 'delete',
  'scripts/parity/scan.ts': 'delete',
  'scripts/parity/screens.ts': 'delete',
  'scripts/parity/sign-in.ts': 'delete',
  'scripts/parity/sources.test.ts': 'delete',
  'scripts/parity/sources.ts': 'delete',
  'scripts/exact-checkout.ts': 'port',
  'scripts/exact.ts': 'port',
  'scripts/lib/rustup.ts': 'port',
  'scripts/lib/api-origin.ts': 'port',
  'scripts/lib/api-origin.test.ts': 'port',
  'scripts/lib/upstream.ts': 'port',
  'scripts/cargo-test.ts': 'port',
  'scripts/a2ui-gen.ts': 'port',
  'scripts/a2ui-gen.test.ts': 'port',
  'scripts/sync-tokens.ts': 'port',
  'scripts/sync-legal.ts': 'port',
  'scripts/gate/stream-proxy.ts': 'port',
}

/** Script files that must be ported before --write can leave the tree at zero. */
export const unported = (scripts: string[]): string[] => scripts.filter((file) => SCRIPT_PLAN[file] !== 'delete')

const MANUAL = [
  'data/build.rs: drop the push_bot_preview cfg, check-cfg and the PUSH_BOT_RUST_PREVIEW read; data/src/infra/constants.rs PREVIEW_SETTING and the preview_refusal that uses it',
  '.github/workflows/ci.yml: drop the `preview` job (test:preview); keep web and linux (after #83); make linux run the full list',
  'data/src/tests.rs:20 and data/src/infra/secret.rs:86 read app.ts with include_str! to check the grants: write the expected grants list in Rust and compare against that. Decide where grants and overlay live after app.ts is gone (data/src/lib.rs answers both)',
  'README.md: the RUST_SOURCES / app.ts paragraph (line ~39), the test table (bun test, typecheck), the repo tree, the scripts/ line and the ts-zero / cutover rows',
  'docs/rust-cutover.md: mark 3c-6 done; docs/screens/*.md lines that name bun test or es-hangul',
  'biome.json / tsconfig.json: drop paths for deleted TS',
  'bun.lock: bun install after package.json changes',
  'then: bun run check, bun run types:check, bun run xtask ts-zero --strict',
]

/** Every TS and JS file left, as `xtask ts-zero --list` names them (the Rust port of the counter). */
export const parseTsList = (output: string): string[] => output.split('\n').flatMap((line) => line.match(/^\s*\d+ {2}(\S.*)$/)?.[1] ?? [])

const tsFiles = (): string[] => {
  const out = spawnSync('bun', ['run', '--silent', 'xtask', 'ts-zero', '--list'], { cwd: root, encoding: 'utf8' })
  if (out.status !== 0) throw new Error(`bun run xtask ts-zero failed: ${out.stderr}`)
  return parseTsList(out.stdout)
}

const git = (...args: string[]) => spawnSync('git', args, { cwd: root, encoding: 'utf8' })

/** The source names a generated app.contract.d.ts declares in its SourceMap. */
export const sourceMapNames = (dts: string): string[] =>
  [...(dts.match(/interface SourceMap \{([\s\S]*?)\n\}/)?.[1] ?? '').matchAll(/^\s*"([A-Za-z0-9]+)":/gm)].map((m) => m[1] ?? '')

const contractSources = (): string[] => {
  const out = spawnSync(process.execPath, ['exact.mjs', 'contract', 'types', 'app.contract', '-o', 'app.contract.d.ts'], { cwd: root, encoding: 'utf8' })
  if (out.status !== 0) throw new Error(`bun exact.mjs contract types failed: ${out.stderr}`)
  const names = sourceMapNames(readFileSync(at('app.contract.d.ts'), 'utf8'))
  if (!names.length) throw new Error('app.contract.d.ts has no SourceMap sources: the generated shape changed')
  return names
}

if (import.meta.main) {
  const write = process.argv.includes('--write')
  const found = tsFiles()
  const scripts = found.filter((file) => file.startsWith('scripts/'))
  const appFiles = found.filter((file) => !file.startsWith('scripts/'))
  const merged = mergeSources(readFileSync(at('data/src/lib.rs'), 'utf8'))
  const rust = rustSourceNames(merged)
  const missing = uncovered(contractSources(), rust)
  const blockers = unported(scripts)
  const renames = git('grep', '-l', 'PREVIEW_SOURCES', '--', 'data')
    .stdout.split('\n')
    .filter(Boolean)
    .filter((f) => f !== 'data/src/lib.rs')

  console.log(`RUST_SOURCES after merge: ${rust.length} sources; the contract has ${rust.length + missing.length}`)
  console.log(missing.length ? `not answered by Rust yet (${missing.length}): ${missing.join(', ')}` : 'every contract source is answered by Rust')
  console.log(`scripts/ TS not ported yet (${blockers.length}): ${blockers.join(', ') || 'none'}`)
  console.log(`rename PREVIEW_SOURCES -> RUST_SOURCES in: ${renames.join(', ') || 'nothing else'}`)
  console.log(`delete ${appFiles.length} app TS files and ${scripts.length - blockers.length} scripts/ files`)
  console.log(
    'package.json: remove scripts typecheck, test, test:preview, contract:sync, parity; drop `typecheck`, `test`, `contract:sync` and `parity` scripts; `xtask ts-zero` in check becomes --strict; remove es-hangul',
  )
  console.log('\nby hand, in the same PR:')
  for (const [i, item] of MANUAL.entries()) console.log(`${i + 1}. ${item}`)

  if (!write) {
    console.log('\ndry run. --write applies the automatic part once the sources are covered, the scripts are ported and the tree is clean.')
    process.exit(0)
  }
  const dirty = git('status', '--porcelain').stdout.trim()
  const refusals = [
    missing.length && `${missing.length} contract sources are not in RUST_SOURCES`,
    blockers.length && `${blockers.length} scripts/ files are not ported`,
    dirty && 'the working tree is not clean (commit or stash first)',
  ].filter(Boolean)
  if (refusals.length) {
    console.error(`\nrefusing --write: ${refusals.join('; ')}`)
    process.exit(1)
  }
  writeFileSync(at('data/src/lib.rs'), merged)
  for (const file of renames) writeFileSync(at(file), readFileSync(at(file), 'utf8').replaceAll('PREVIEW_SOURCES', 'RUST_SOURCES'))
  writeFileSync(at('package.json'), trimPackage(readFileSync(at('package.json'), 'utf8')))
  const removed = git('rm', '-q', '-f', '--ignore-unmatch', '--', ...found)
  if (removed.status !== 0) throw new Error(removed.stderr)
  console.log('\napplied. do the by-hand list, then bun run xtask ts-zero --strict.')
}
