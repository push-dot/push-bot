import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { FIXTURES, recordAll } from './parity/record'

test('the parity fixtures are what the TypeScript sources answer now (bun tests/parity/record.ts rewrites them)', async () => {
  const all = JSON.parse(JSON.stringify(await recordAll()))
  for (const [name, path] of Object.entries(FIXTURES)) expect(JSON.parse(readFileSync(path, 'utf8'))).toEqual(all[name])
})
