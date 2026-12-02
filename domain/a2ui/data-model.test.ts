import { expect, test } from 'bun:test'
import { readPointer, resolveBoolean, resolveStrings, writePointer } from './data-model'

test('a pointer reads nested keys, array indexes and escaped tokens', () => {
  const model = { a: { 'b/c': [10, { '~d': true }] } }
  expect(readPointer(model, '/')).toEqual(model)
  expect(readPointer(model, '/a/b~1c/0')).toBe(10)
  expect(readPointer(model, '/a/b~1c/1/~0d')).toBe(true)
  expect(readPointer(model, '/a/missing/x')).toBeUndefined()
  expect(readPointer(model, '/toString')).toBeUndefined()
})

test('a write returns a new model and leaves the old one as it was', () => {
  const model = { open: true, selected: { q: ['a'] }, list: [1, 2] }
  const next = writePointer(writePointer(writePointer(model, '/open', false), '/selected/q', ['b']), '/list/1', 3)
  expect(next).toEqual({ open: false, selected: { q: ['b'] }, list: [1, 3] })
  expect(model).toEqual({ open: true, selected: { q: ['a'] }, list: [1, 2] })
  expect(writePointer(model, '/', { x: 1 })).toEqual({ x: 1 })
  expect(writePointer(model, '/new/deep', 1)).toMatchObject({ new: { deep: 1 } })
})

test('typed reads reject a bound value of the wrong shape', () => {
  const model = { flag: 'yes', ids: ['a', 2] }
  expect(resolveBoolean({ '@path': '/flag' }, model)).toBeUndefined()
  expect(resolveStrings({ '@path': '/ids' }, model)).toBeUndefined()
  expect(resolveBoolean(true, model)).toBe(true)
})
