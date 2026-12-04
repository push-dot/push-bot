import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { FIXTURE, recordAll } from './parity/record'

test('the parity fixture is what the TypeScript sources answer now (bun tests/parity/record.ts rewrites it)', async () => {
  expect(JSON.parse(readFileSync(FIXTURE, 'utf8'))).toEqual(JSON.parse(JSON.stringify(await recordAll())))
})
