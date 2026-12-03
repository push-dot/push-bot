import { expect, test } from 'bun:test'
import { FIXTURE_NAMES, fixture, rawFixture } from '../../tests/a2ui-fixtures'
import { A2UI_VERSIONS } from './constants'
import { resolveString, resolveTodoItems } from './data-model'
import { parseFrame, walk } from './parse'
import { COMPONENT_REGISTRY } from './registry'
import type { A2uiNode, NodeOf } from './types'

const nodes = (name: string, version: (typeof A2UI_VERSIONS)[number] = 'v0.9.1') => [...walk(fixture(name, version).root)]

const only = <T extends A2uiNode['type']>(name: string, type: T) => {
  const found = nodes(name).filter((n): n is NodeOf<T> => n.type === type)
  expect(found).toHaveLength(1)
  return found[0] as NodeOf<T>
}

const frame = (components: unknown[], extra: Record<string, unknown> = {}) => ({
  type: 'a2ui',
  kind: 'result',
  surfaceId: 's1',
  messages: [
    { version: 'v0.9.1', createSurface: { surfaceId: 's1', catalogId: 'c' } },
    { version: 'v0.9.1', updateComponents: { surfaceId: 's1', components } },
    { version: 'v0.9.1', updateDataModel: { surfaceId: 's1', path: '/', value: {} } },
  ],
  ...extra,
})

const rootOf = (components: unknown[]) => {
  const result = parseFrame(frame(components) as never)
  if (!result.ok) throw new Error(result.reason)
  return result.surface.root
}

test('the catalog registry covers the 25 catalog components, plus Unsupported as the 26th node type', () => {
  const types = Object.keys(COMPONENT_REGISTRY)
  expect(types).toHaveLength(25)
  expect(types).not.toContain('Unsupported')
})

test('every fixture of both versions parses into a tree with no fallback node, keeping the frame kind and version', () => {
  expect(FIXTURE_NAMES.length).toBeGreaterThanOrEqual(23)
  for (const version of A2UI_VERSIONS) {
    for (const name of FIXTURE_NAMES) {
      const surface = fixture(name, version)
      const raw = rawFixture(name, version) as { kind: string; surfaceId: string }
      expect(surface.version).toBe(version)
      expect(surface.kind).toBe(raw.kind as never)
      expect(surface.surfaceId).toBe(raw.surfaceId)
      expect([...walk(surface.root)].filter((n) => n.type === 'Unsupported')).toEqual([])
    }
  }
})

test('the two protocol versions of a fixture normalize to the same tree and data model', () => {
  for (const name of FIXTURE_NAMES) {
    const old = fixture(name, 'v0.9.1')
    const next = fixture(name, '1.0')
    expect({ root: next.root, model: next.model }).toEqual({ root: old.root, model: old.model })
  }
})

test('each card kind has the root the server contract names', () => {
  const rootTypes = Object.fromEntries(FIXTURE_NAMES.map((name) => [name, fixture(name).root.type]))
  expect(rootTypes).toMatchObject({
    'approval-tool': 'Column',
    'approval-edit': 'Column',
    'choice-single': 'PushChoice',
    diff: 'PushDiff',
    fit: 'PushFit',
    paper: 'PushDocument',
    'plan-strategy': 'PushPlan',
    result: 'Column',
    todo: 'PushTodo',
  })
  expect(nodes('approval-edit').map((n) => `${n.id}:${n.type}`)).toEqual(['root:Column', 'title:Text', 'diff:PushDiff', 'choice:PushChoice'])
})

test('a surface title reads as a heading in both versions, other text as body', () => {
  for (const version of A2UI_VERSIONS) {
    const styles = nodes('approval-site', version).flatMap((n) => (n.type === 'Text' ? [[n.id, n.style]] : []))
    expect(styles).toEqual([
      ['title', 'heading'],
      ['detail', 'body'],
    ])
  }
})

test('bound props resolve against the data model', () => {
  const todo = fixture('todo')
  const node = only('todo', 'PushTodo')
  expect(node.items).toEqual({ '@path': '/items' })
  expect(resolveTodoItems(node.items, todo.model).map((i) => i.state)).toEqual(['done', 'running', 'waiting'])
  const result = fixture('result')
  const summary = [...walk(result.root)].find((n) => n.id === 'summary')
  expect(summary?.type === 'Text' && resolveString(summary.text, result.model)).toStartWith('다 됐어요!')
})

test('display cards keep their content', () => {
  expect(only('diff', 'PushDiff').lines.map((l) => l.sign)).toEqual(['-', '+'])
  expect(only('approval-edit', 'PushDiff').documentId).toBe('00000000-0000-4000-8000-00000000d0c1')
  expect(only('fit', 'PushFit')).toMatchObject({ score: '6.9', locked: false, missing: ['Kafka', 'MSA'] })
  expect(only('fit', 'PushFit').items).toHaveLength(5)
  expect(only('fit-locked', 'PushFit')).toMatchObject({ locked: true, items: [] })
  expect(only('fit-boost', 'PushFit').rounds).toHaveLength(1)
  expect(only('paper', 'PushDocument')).toMatchObject({ status: 'writing', share: false, actions: [] })
  expect(only('result-save-failed', 'PushDocument').actions).toEqual([{ id: 'retry_save', label: '다시 저장하기' }])
  expect(only('plan-feedback', 'PushPlan').rows.map((r) => r.tone)).toEqual(['accent', 'accent'])
})

test('a document keeps only allowlisted actions and drops their method and path', () => {
  const root = rootOf([
    {
      id: 'root',
      component: 'PushDocument',
      status: 'done',
      title: 't',
      name: 'n',
      actions: [
        { id: 'convert', label: '변환', method: 'POST', path: '/api/v1/documents/d1/profile' },
        { id: 'delete_account', label: 'x', method: 'DELETE', path: '/api/v1/me' },
      ],
    },
  ])
  expect(root.type === 'PushDocument' && root.actions).toEqual([{ id: 'convert', label: '변환' }])
})

test('an unknown, missing, self-containing or malformed component becomes a fallback node and its siblings still render', () => {
  const root = rootOf([
    { id: 'root', component: 'Column', children: ['ok', 'future', 'ghost', 'bad', 'loop'] },
    { id: 'ok', component: 'Text', text: 'hi' },
    { id: 'future', component: 'PushQuiz', question: '?' },
    { id: 'bad', component: 'PushFit', score: 6.9, sentence: 's' },
    { id: 'loop', component: 'Card', child: 'loop' },
  ])
  expect(root.type === 'Column' && root.children.map((c) => (c.type === 'Unsupported' ? `${c.id}:${c.component}` : c.type))).toEqual([
    'Text',
    'future:PushQuiz',
    'ghost:',
    'bad:PushFit',
    'Card',
  ])
  const loop = root.type === 'Column' ? root.children[4] : undefined
  expect(loop?.type === 'Card' && loop.child.type).toBe('Unsupported')
})

test('template children fall back instead of guessing per-item scope', () => {
  const root = rootOf([{ id: 'root', component: 'List', children: { componentId: 'row', path: '/rows' } }])
  expect(root).toMatchObject({ type: 'Unsupported', component: 'List' })
})

test('basic catalog components normalize their bindings and child references', () => {
  const root = rootOf([
    { id: 'root', component: 'Card', child: 'btn' },
    { id: 'btn', component: 'Button', child: 'label', variant: 'primary', action: { event: { name: 'go', context: { q: { path: '/q' }, n: 1 } } } },
    { id: 'label', component: 'Text', text: { path: '/label' }, variant: 'caption' },
  ])
  expect(root).toEqual({
    id: 'root',
    type: 'Card',
    child: {
      id: 'btn',
      type: 'Button',
      variant: 'primary',
      action: { name: 'go', context: { q: { '@path': '/q' }, n: 1 } },
      child: { id: 'label', type: 'Text', text: { '@path': '/label' }, style: 'caption' },
    },
  })
})

test('a binding uses the key of its own protocol version', () => {
  const v1 = rawFixture('todo', '1.0') as unknown as { messages: { updateComponents?: { components: Record<string, unknown>[] } }[] }
  const components = v1.messages.find((m) => m.updateComponents)?.updateComponents?.components ?? []
  components[0] = { ...components[0], items: { path: '/items' } }
  const result = parseFrame(v1 as never)
  expect(result.ok && result.surface.root.type).toBe('Unsupported')
})

test('frames that break the envelope are rejected with a reason', () => {
  const bad: [string, unknown][] = [
    ['not an object', 'x'],
    ['another type', { ...frame([]), type: 'token' }],
    ['unknown kind', frame([], { kind: 'quiz' })],
    ['no surfaceId', frame([], { surfaceId: '' })],
    ['unknown version', { ...frame([]), messages: [{ version: '2.0', createSurface: { surfaceId: 's1' } }] }],
    ['mixed versions', { ...frame([]), messages: [{ version: '1.0', updateComponents: { surfaceId: 's1', components: [] } }, ...frame([]).messages] }],
    ['other surface', { ...frame([]), messages: [{ version: 'v0.9.1', updateComponents: { surfaceId: 's2', components: [] } }] }],
    ['no components', { ...frame([]), messages: [{ version: 'v0.9.1', createSurface: { surfaceId: 's1', catalogId: 'c' } }] }],
  ]
  for (const [label, input] of bad) expect([label, parseFrame(input as never).ok]).toEqual([label, false])
})
