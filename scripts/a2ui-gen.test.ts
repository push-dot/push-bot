import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { LEVELS_PATH, levelsSource, TESTS_PATH, testsSource } from './a2ui-gen'

test('the generated renderer levels and fixture render tests are current (bun scripts/a2ui-gen.ts --write)', () => {
  expect(readFileSync(LEVELS_PATH, 'utf8')).toBe(levelsSource())
  expect(readFileSync(TESTS_PATH, 'utf8')).toBe(testsSource())
})
