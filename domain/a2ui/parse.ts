import type { A2uiFrame, A2uiKind, A2uiVersion } from '../../data/api/contract/a2ui'
import { A2UI_BINDING_KEY, A2UI_CARD_KINDS, A2UI_ROOT_ID, A2UI_VERSIONS } from './constants'
import { writePointer } from './data-model'
import { InvalidProp, isRaw, number, optional, type Raw, type Read, string } from './read'
import { type BuildContext, COMPONENT_REGISTRY, type ComponentParser, isCatalogType } from './registry'
import type { A2uiNode, CatalogType, DataModel, ParseResult, UnsupportedNode } from './types'

const unsupported = (id: string, component: string, reason: string): UnsupportedNode => ({ id, type: 'Unsupported', component, reason })

const buildTree = (components: readonly unknown[], version: A2uiVersion): A2uiNode => {
  const byId = new Map<string, Raw>()
  for (const component of components) if (isRaw(component) && typeof component.id === 'string') byId.set(component.id, component)

  const build = (id: string, trail: ReadonlySet<string>): A2uiNode => {
    const props = byId.get(id)
    if (!props) return unsupported(id, '', `component ${id} is missing`)
    const type = props.component
    if (trail.has(id)) return unsupported(id, String(type), `component ${id} contains itself`)
    if (!isCatalogType(type)) return unsupported(id, String(type), `component type ${String(type)} is not in the catalog`)
    const inner = new Set(trail).add(id)
    const child: Read<A2uiNode> = (value, at) => build(string(value, at), inner)
    const ctx: BuildContext = {
      dyn: (literal) => (value, at) => {
        if (!isRaw(value) || !(A2UI_BINDING_KEY[version] in value)) return literal(value, at)
        return { '@path': string(value[A2UI_BINDING_KEY[version]], at) }
      },
      child,
      children: (value, at) => {
        if (!Array.isArray(value)) throw new InvalidProp(`${at}: template children are not supported`)
        return value.map((v, i) => child(v, `${at}[${i}]`))
      },
    }
    try {
      const parse = COMPONENT_REGISTRY[type] as ComponentParser<CatalogType>
      const weight = optional(number)(props.weight, 'weight')
      return { id, type, ...(weight === undefined ? {} : { weight }), ...parse(props, ctx, id) } as A2uiNode
    } catch (error) {
      if (error instanceof InvalidProp) return unsupported(id, type, error.message)
      throw error
    }
  }

  return build(A2UI_ROOT_ID, new Set())
}

const isVersion = (value: unknown): value is A2uiVersion => A2UI_VERSIONS.includes(value as A2uiVersion)

const isCardKind = (value: unknown): value is A2uiKind => A2UI_CARD_KINDS.includes(value as A2uiKind)

const MESSAGE_KEYS = ['createSurface', 'updateComponents', 'updateDataModel'] as const

const fail = (reason: string): ParseResult => ({ ok: false, reason })

export const parseFrame = (input: A2uiFrame): ParseResult => {
  const frame: unknown = input
  if (!isRaw(frame) || frame.type !== 'a2ui') return fail('not an a2ui frame')
  const { kind, surfaceId, messages } = frame
  if (!isCardKind(kind)) return fail(`unknown card kind ${String(kind)}`)
  if (typeof surfaceId !== 'string' || !surfaceId) return fail('surfaceId is missing')
  if (!Array.isArray(messages) || messages.length === 0) return fail('messages are missing')

  const first = messages[0]
  const version = isRaw(first) ? first.version : undefined
  if (!isVersion(version)) return fail(`unknown version ${String(version)}`)

  let components: readonly unknown[] | undefined
  let model: DataModel = {}
  for (const message of messages) {
    if (!isRaw(message) || message.version !== version) return fail('messages mix versions')
    const key = MESSAGE_KEYS.find((k) => isRaw(message[k]))
    const body = key && (message[key] as Raw)
    if (!key || !body) return fail('unknown message')
    if (body.surfaceId !== surfaceId) return fail(`${key} names another surface`)
    if (key === 'updateComponents') {
      if (!Array.isArray(body.components)) return fail('updateComponents has no components')
      components = body.components
    }
    if (key === 'updateDataModel') {
      const path = body.path ?? '/'
      if (typeof path !== 'string') return fail('updateDataModel path is not a string')
      model = writePointer(model, path, body.value)
    }
  }
  if (!components) return fail('no updateComponents')
  return { ok: true, surface: { surfaceId, kind, version, root: buildTree(components, version), model } }
}

export const walk = function* (node: A2uiNode): Generator<A2uiNode> {
  yield node
  switch (node.type) {
    case 'Row':
    case 'Column':
    case 'List':
      for (const child of node.children) yield* walk(child)
      return
    case 'Card':
    case 'Button':
      yield* walk(node.child)
      return
    case 'Tabs':
      for (const tab of node.tabs) yield* walk(tab.child)
      return
    case 'Modal':
      yield* walk(node.trigger)
      yield* walk(node.content)
      return
  }
}
