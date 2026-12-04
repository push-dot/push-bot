import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { FEATURES, fixtureOf, ZONE } from './sources'

test('the parity fixtures are what the TypeScript sources answer now (TZ=Asia/Seoul bun scripts/parity/sources.ts rewrites them)', () => {
  const run = Bun.spawnSync(['bun', resolve(import.meta.dir, 'sources.ts'), '--print'], { env: { ...process.env, TZ: ZONE } })
  expect(run.stderr.toString()).toBe('')
  const recorded = JSON.parse(run.stdout.toString()) as Record<string, unknown>
  for (const feature of FEATURES) expect(JSON.parse(readFileSync(fixtureOf(feature), 'utf8'))).toEqual(recorded[feature])
})
