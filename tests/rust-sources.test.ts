import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const read = (path: string) => readFileSync(resolve(import.meta.dir, '..', path), 'utf8')
const quoted = (text: string) => [...text.matchAll(/["']([A-Za-z0-9]+)["']/g)].map((m) => m[1]).sort()

test('the sources app.ts leaves to Rust are the ones the Rust crate answers', () => {
  const rust = read('data/src/lib.rs').match(/RUST_SOURCES: &\[&str\] = &\[([^\]]*)\]/)?.[1]
  const ts = read('app.ts').match(/type RustSource =([^\n]*)/)?.[1]
  expect(rust).toBeDefined()
  expect(ts).toBeDefined()
  expect(quoted(ts ?? '')).toEqual(quoted(rust ?? ''))
  expect(quoted(rust ?? '').length).toBeGreaterThan(0)
})
