export class InvalidProp extends Error {}

export type Raw = Readonly<Record<string, unknown>>

export type Read<T> = (value: unknown, at: string) => T

const fail = (at: string, expected: string): never => {
  throw new InvalidProp(`${at}: expected ${expected}`)
}

export const isRaw = (value: unknown): value is Raw => typeof value === 'object' && value !== null && !Array.isArray(value)

export const string: Read<string> = (value, at) => (typeof value === 'string' ? value : fail(at, 'a string'))

export const number: Read<number> = (value, at) => (typeof value === 'number' && Number.isFinite(value) ? value : fail(at, 'a number'))

export const boolean: Read<boolean> = (value, at) => (typeof value === 'boolean' ? value : fail(at, 'a boolean'))

export const raw: Read<Raw> = (value, at) => (isRaw(value) ? value : fail(at, 'an object'))

export const oneOf =
  <const T extends string>(values: readonly T[]): Read<T> =>
  (value, at) =>
    values.includes(value as T) ? (value as T) : fail(at, values.join(' | '))

export const list =
  <T>(item: Read<T>): Read<T[]> =>
  (value, at) =>
    Array.isArray(value) ? value.map((v, i) => item(v, `${at}[${i}]`)) : fail(at, 'an array')

export const record =
  <T>(item: Read<T>): Read<Record<string, T>> =>
  (value, at) =>
    Object.fromEntries(Object.entries(raw(value, at)).map(([k, v]) => [k, item(v, `${at}.${k}`)]))

export const optional =
  <T>(read: Read<T>): Read<T | undefined> =>
  (value, at) =>
    value === undefined ? undefined : read(value, at)

export const withDefault =
  <T>(read: Read<T>, fallback: T): Read<T> =>
  (value, at) =>
    value === undefined ? fallback : read(value, at)

export const unknownValue: Read<unknown> = (value) => value
