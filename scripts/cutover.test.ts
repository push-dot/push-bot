import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { mergeSources, rustSourceNames, SCRIPT_PLAN, sourceMapNames, trimPackage, uncovered, unported } from './cutover'
import { tsFiles } from './ts-zero'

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
      check: 'bun run types && bun run typecheck && bun run lint && bun scripts/ts-zero.ts && bun run test && bun run test:rust',
    },
    dependencies: { 'es-hangul': '1', keep: '1' },
  })
  const pkg = JSON.parse(trimPackage(text))
  expect(pkg.scripts).toEqual({ check: 'bun run types && bun run lint && bun scripts/ts-zero.ts --strict && bun run test:rust' })
  expect(pkg.dependencies).toEqual({ keep: '1' })
})

test('every file in scripts/ has a plan, and only deletable ones do not block', () => {
  const scripts = tsFiles()
    .map((f) => f.file)
    .filter((f) => f.startsWith('scripts/'))
  expect(scripts.filter((f) => !(f in SCRIPT_PLAN))).toEqual([])
  expect(unported(['scripts/parity/run.ts', 'scripts/exact.ts'])).toEqual(['scripts/exact.ts'])
})

test('ts-zero counts what the old allow-list missed and fails strict on it', () => {
  const root = resolve(import.meta.dir, '..')
  const tmp = resolve(root, 'screens/me/zz-strict-probe.tsx')
  Bun.write(tmp, 'export {}\n')
  try {
    expect(tsFiles().some((f) => f.file === 'screens/me/zz-strict-probe.tsx')).toBe(true)
    expect(spawnSync(process.execPath, ['scripts/ts-zero.ts', '--strict'], { cwd: root }).status).toBe(1)
  } finally {
    spawnSync('rm', ['-f', tmp])
  }
})
