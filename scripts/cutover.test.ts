import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { mergeSources, parseTsList, rustSourceNames, SCRIPT_PLAN, sourceMapNames, trimPackage, uncovered, unported } from './cutover'

const lib = [
  '#[cfg(not(push_bot_preview))]',
  'pub const RUST_SOURCES: &[&str] = &["termsDocument"];',
  'pub const PREVIEW_SOURCES: &[&str] = &[',
  '    "termsDocument",',
  '    "access",',
  '];',
  '#[cfg(push_bot_preview)]',
  'pub const RUST_SOURCES: &[&str] = PREVIEW_SOURCES;',
  'pub struct PushBot;',
  '',
].join('\n')

test('the preview list becomes the only RUST_SOURCES', () => {
  expect(mergeSources(lib)).toBe(['pub const RUST_SOURCES: &[&str] = &[', '    "termsDocument",', '    "access",', '];', 'pub struct PushBot;', ''].join('\n'))
  expect(() => mergeSources('pub struct PushBot;')).toThrow()
  expect(rustSourceNames(mergeSources(lib))).toEqual(['termsDocument', 'access'])
})

test('the contract sources are the SourceMap keys', () => {
  expect(sourceMapNames('export interface SourceMap {\n  "a": { args: [] };\n  "bC": { args: [T0] };\n}\nx')).toEqual(['a', 'bC'])
})

test('a contract source Rust does not answer is named', () => {
  expect(uncovered(['a', 'b', 'c'], ['a', 'c'])).toEqual(['b'])
  expect(uncovered(['a'], ['a', 'x'])).toEqual([])
})

test('package.json loses the TS-only scripts and dependency, and ts-zero turns strict', () => {
  const text = JSON.stringify({
    scripts: {
      typecheck: 'x',
      test: 'x',
      'test:preview': 'x',
      check: 'bun run types && bun run typecheck && bun run lint && bun run xtask ts-zero && bun run test && bun run test:rust',
    },
    dependencies: { 'es-hangul': '1', keep: '1' },
  })
  const pkg = JSON.parse(trimPackage(text))
  expect(pkg.scripts).toEqual({ check: 'bun run types && bun run lint && bun run xtask ts-zero --strict && bun run test:rust' })
  expect(pkg.dependencies).toEqual({ keep: '1' })
})

const tsList = () =>
  parseTsList(spawnSync('bun', ['run', '--silent', 'xtask', 'ts-zero', '--list'], { cwd: resolve(import.meta.dir, '..'), encoding: 'utf8' }).stdout)

test('every file in scripts/ has a plan, and only deletable ones do not block', () => {
  const scripts = tsList().filter((f) => f.startsWith('scripts/'))
  expect(scripts.length).toBeGreaterThan(0)
  expect(scripts.filter((f) => !(f in SCRIPT_PLAN))).toEqual([])
  expect(unported(['scripts/parity/run.ts', 'scripts/exact-checkout.ts'])).toEqual(['scripts/exact-checkout.ts'])
})

test('the list xtask prints parses back to its files', () => {
  expect(parseTsList('   12  a/b.ts\n  300  c d.ts\ngroup 1 files 3 lines\nTypeScript and JavaScript left: 2 files, 312 lines\n')).toEqual(['a/b.ts', 'c d.ts'])
})

test('cutover.ts reaches only files that survive until its own --write', () => {
  const source = readFileSync(resolve(import.meta.dir, 'cutover.ts'), 'utf8')
  const local = [...source.matchAll(/from '(\.[^']+)'/g)].map((m) => `scripts/${(m[1] ?? '').replace(/^\.\//, '')}.ts`)
  expect(local.filter((file) => SCRIPT_PLAN[file] !== 'delete')).toEqual([])
})
