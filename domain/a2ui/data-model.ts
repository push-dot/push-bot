import type { Binding, DataModel, Dyn, Selection, TodoItem } from './types'

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

export const isBinding = (value: unknown): value is Binding => isRecord(value) && typeof value['@path'] === 'string'

const tokensOf = (pointer: string) =>
  pointer
    .split('/')
    .slice(1)
    .filter((token, i, all) => token !== '' || i < all.length - 1)
    .map((token) => token.replaceAll('~1', '/').replaceAll('~0', '~'))

const step = (value: unknown, token: string): unknown => {
  if (Array.isArray(value)) return /^\d+$/.test(token) ? value[Number(token)] : undefined
  return isRecord(value) && Object.hasOwn(value, token) ? value[token] : undefined
}

export const readPointer = (model: DataModel, pointer: string): unknown => tokensOf(pointer).reduce<unknown>(step, model)

const writeAt = (target: unknown, [token, ...rest]: string[], value: unknown): unknown => {
  if (token === undefined) return value
  if (Array.isArray(target) && /^\d+$/.test(token)) return target.map((item, i) => (i === Number(token) ? writeAt(item, rest, value) : item))
  const record = isRecord(target) ? target : {}
  return { ...record, [token]: writeAt(record[token], rest, value) }
}

export const writePointer = (model: DataModel, pointer: string, value: unknown): DataModel => {
  const next = writeAt(model, tokensOf(pointer), value)
  return isRecord(next) ? next : {}
}

export const resolve = <T>(value: Dyn<T> | undefined, model: DataModel): unknown => (isBinding(value) ? readPointer(model, value['@path']) : value)

export const pathOf = (value: Dyn<unknown> | undefined, fallback: string) => (isBinding(value) ? value['@path'] : fallback)

const isStrings = (value: unknown): value is string[] => Array.isArray(value) && value.every((item) => typeof item === 'string')

export const resolveString = (value: Dyn<string> | undefined, model: DataModel) => {
  const resolved = resolve(value, model)
  return typeof resolved === 'string' ? resolved : undefined
}

export const resolveBoolean = (value: Dyn<boolean> | undefined, model: DataModel) => {
  const resolved = resolve(value, model)
  return typeof resolved === 'boolean' ? resolved : undefined
}

export const resolveNumber = (value: Dyn<number> | undefined, model: DataModel) => {
  const resolved = resolve(value, model)
  return typeof resolved === 'number' && Number.isFinite(resolved) ? resolved : undefined
}

export const resolveStrings = (value: Dyn<string[]> | undefined, model: DataModel) => {
  const resolved = resolve(value, model)
  return isStrings(resolved) ? resolved : undefined
}

export const isSelection = (value: unknown): value is Selection => isRecord(value) && Object.values(value).every(isStrings)

const TODO_STATES: readonly unknown[] = ['done', 'running', 'waiting']

const isTodoItem = (value: unknown): value is TodoItem => isRecord(value) && typeof value.text === 'string' && TODO_STATES.includes(value.state)

export const resolveTodoItems = (value: Dyn<TodoItem[]>, model: DataModel): TodoItem[] => {
  const resolved = resolve(value, model)
  return Array.isArray(resolved) ? resolved.filter(isTodoItem) : []
}
