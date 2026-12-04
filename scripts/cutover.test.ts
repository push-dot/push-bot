import { expect, test } from 'bun:test'
import { mergeSources, trimPackage } from './cutover'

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
})

test('package.json loses the TS-only scripts and dependency', () => {
  const text = JSON.stringify({
    scripts: {
      typecheck: 'x',
      test: 'x',
      'test:preview': 'x',
      check: 'bun run types && bun run typecheck && bun run lint && bun run test && bun run test:rust',
    },
    dependencies: { 'es-hangul': '1', keep: '1' },
  })
  const pkg = JSON.parse(trimPackage(text))
  expect(pkg.scripts).toEqual({ check: 'bun run types && bun run lint && bun run test:rust' })
  expect(pkg.dependencies).toEqual({ keep: '1' })
})
