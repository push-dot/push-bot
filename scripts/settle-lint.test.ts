import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { contractTests, unsettledTaps } from './settle-lint'

const run = (steps: string[]) => unsettledTaps(['test "t"', ...steps.map((s) => `  ${s}`)].join('\n'))

test('a tap in a sheet right after the tap that opened it is reported', () => {
  expect(run(['tap "doc-more"', 'tap "doc-rename"']).map((f) => f.line)).toEqual([3])
  expect(run(['tap "bot-b1" contextmenu', 'tap "menu-profile"']).map((f) => f.line)).toEqual([3])
  expect(run(['tap "doc-more"', 'type "name" "x"']).map((f) => f.line)).toEqual([3])
})

test('clock settle, or clock +N of 300 or more, ends the transition; clock data does not', () => {
  expect(run(['tap "doc-more"', 'clock settle', 'tap "doc-rename"'])).toEqual([])
  expect(run(['tap "doc-more"', 'clock +400', 'tap "doc-rename"'])).toEqual([])
  expect(run(['tap "doc-more"', 'clock +100', 'tap "doc-rename"']).length).toBe(1)
  expect(run(['tap "doc-more"', 'clock data', 'tap "doc-rename"']).length).toBe(1)
})

test('expects and answers between the two taps do not count as waiting', () => {
  expect(run(['tap "doc-more"', 'expect tree has "doc-rename"', 'tap "doc-rename"']).length).toBe(1)
})

test('taps that stay on their screen need no settle, and a new test starts clean', () => {
  expect(run(['tap "swatch-sky"', 'tap "color-apply"'])).toEqual([])
  expect(unsettledTaps('test "a"\n  tap "doc-more"\ntest "b"\n  tap "doc-rename"')).toEqual([])
})

test('every screen test in the repo settles after the taps that open something', () => {
  const unsettled = contractTests('.').flatMap((file) =>
    unsettledTaps(readFileSync(file, 'utf8')).map((f) => `${file}:${f.line}: ${f.step} (after ${f.opened})`),
  )
  expect(unsettled).toEqual([])
})
