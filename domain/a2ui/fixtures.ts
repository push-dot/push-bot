import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseFrame } from './parse'
import type { A2uiSurface, A2uiVersion } from './types'

const DIRS: Record<A2uiVersion, string> = { 'v0.9.1': join(import.meta.dir, 'fixtures'), '1.0': join(import.meta.dir, 'fixtures', 'v1.0') }

export const FIXTURE_NAMES = readdirSync(DIRS['v0.9.1'])
  .filter((name) => name.endsWith('.json'))
  .map((name) => name.replace(/\.json$/, ''))
  .sort()

export const rawFixture = (name: string, version: A2uiVersion): unknown => JSON.parse(readFileSync(join(DIRS[version], `${name}.json`), 'utf8'))

export const fixture = (name: string, version: A2uiVersion = 'v0.9.1'): A2uiSurface => {
  const result = parseFrame(rawFixture(name, version))
  if (!result.ok) throw new Error(`${version}/${name}: ${result.reason}`)
  return result.surface
}
