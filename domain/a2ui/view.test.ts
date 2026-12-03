import { expect, test } from 'bun:test'
import type { A2uiVersion } from '../../data/api/contract/a2ui'
import { card, cardOfFrame, FIXTURE_NAMES, rawFixture } from '../../tests/a2ui-fixtures'
import { keepHangulWords, WORD_JOINER } from '../text'
import { withModel } from './answer'
import { A2UI_VERSIONS } from './constants'
import { applyEdits, IGNORE_PRESS, type ModelEdit, type NodeView, type PressView, surfaceView, type ViewInput } from './view'

const input = (name: string, rest: Partial<ViewInput> = {}, version: A2uiVersion = 'v0.9.1'): ViewInput => ({
  ...card(name, version),
  edits: [],
  interactive: true,
  busy: false,
  newestResult: '',
  ...rest,
})

const node = (nodes: NodeView[], type: NodeView['type']) => {
  const found = nodes.find((n) => n.type === type)
  if (!found) throw new Error(`no ${type}`)
  return found
}

const choiceOf = (name: string, rest?: Partial<ViewInput>) => {
  const choice = node(surfaceView(input(name, rest)).nodes, 'PushChoice').choice[0]
  if (!choice) throw new Error('no choice payload')
  return choice
}

const option = (name: string, id: string, rest?: Partial<ViewInput>) => {
  const found = choiceOf(name, rest)
    .questions.flatMap((q) => q.options)
    .find((o) => o.id === id)
  if (!found) throw new Error(`no option ${id}`)
  return found
}

test('every fixture in both versions flattens root first, every child id present, with one payload per node', () => {
  for (const version of A2UI_VERSIONS) {
    for (const name of FIXTURE_NAMES) {
      const view = surfaceView({ ...input(name), ...card(name, version) })
      expect([name, view.ok]).toEqual([name, true])
      expect(view.nodes[0]?.id).toBe(view.root)
      const ids = new Set(view.nodes.map((n) => n.id))
      for (const n of view.nodes) for (const c of n.children) expect(ids.has(c)).toBe(true)
      expect(view.nodes.some((n) => n.type === 'Unsupported')).toBe(false)
    }
  }
})

test('a tap that picks writes the selection; applying its edits gives the next view', () => {
  const tap = option('choice-multiple', 'cover_letter').press
  expect(tap.kind).toBe('select')
  const next = option('choice-multiple', 'cover_letter', { edits: tap.edits })
  expect(next.on).toBe(true)
  const submit = choiceOf('choice-multiple', { edits: tap.edits }).submit[0]
  expect(submit?.enabled).toBe(true)
  expect(submit?.press).toMatchObject({ kind: 'answer', optionId: 'cover_letter', optionIds: [] })
})

test('an answer press carries the body; the closing patch the chat appends shows the pick', () => {
  const press = option('choice-single', 'ready').press
  expect(press).toEqual({ ...IGNORE_PRESS, kind: 'answer', optionId: 'ready' })
  const base = card('choice-single')
  const closed = choiceOf('choice-single', {
    messages: JSON.stringify(withModel(JSON.parse(base.messages), base.surfaceId, { open: false, picked: ['ready'] })),
  })
  expect(closed.open).toBe(false)
  expect(closed.questions[0]?.options.map((o) => [o.id, o.on, o.dim])).toEqual([
    ['ready', true, false],
    ['cancel', false, true],
  ])
})

test('nothing answers on a surface the chat has not made interactive', () => {
  expect(option('approval-tool', 'approve', { interactive: false }).press.kind).toBe('ignore')
  expect(choiceOf('approval-tool', { interactive: false }).live).toBe(false)
})

const effectOf = (press: PressView | undefined) => press?.effect

test.each(A2UI_VERSIONS)('local presses carry the effect the chat acts on (%s)', (version) => {
  const diff = node(surfaceView(input('approval-edit', {}, version)).nodes, 'PushDiff').diff[0]
  expect(effectOf(diff?.review[0])).toMatchObject({ type: 'openReview' })
  expect(effectOf(diff?.review[0])?.lines).toHaveLength(4)
  const doc = node(surfaceView(input('result', {}, version)).nodes, 'PushDocument').document[0]
  expect(effectOf(doc?.share[0])).toMatchObject({ type: 'share', documentId: '00000000-0000-4000-8000-00000000d0c1' })
  expect(node(surfaceView(input('paper', {}, version)).nodes, 'PushDocument').document[0]?.actions).toEqual([])
  const fit = node(surfaceView(input('fit-locked', {}, version)).nodes, 'PushFit').fit[0]
  expect(fit?.upgrade.effect.type).toBe('openPlan')
  expect(fit?.bars.map((b) => b.number)).toEqual(['', '', ''])
  const failed = rawFixture('result-save-failed', version)
  const retry = (newestResult: string) =>
    node(surfaceView(input('result-save-failed', { newestResult }, version)).nodes, 'PushDocument').document[0]?.actions[0]?.press
  expect(retry(failed.surfaceId)?.effect).toMatchObject({ type: 'send', text: '내 서류에 저장해 줘' })
  expect(retry('newer')?.kind).toBe('ignore')
})

test('edits replay in order, and an edit without a path or with a bad value is skipped', () => {
  const edits: ModelEdit[] = [
    { path: '/a', kind: 'number', value: '2' },
    { path: '/b', kind: 'boolean', value: 'true' },
    { path: '/a', kind: 'string', value: 'x' },
    { path: '', kind: 'string', value: 'lost' },
    { path: '/c', kind: 'json', value: '{' },
    { path: '/d', kind: 'json', value: '["p"]' },
  ]
  expect(applyEdits({ a: 1 }, edits)).toEqual({ a: 'x', b: true, d: ['p'] })
})

test('a frame that does not parse is a view with the reason, and a container below the depth limit is Unsupported', () => {
  expect(surfaceView(input('todo', { messages: '{' }))).toMatchObject({ ok: false, reason: 'messages are not JSON' })
  const nested = (depth: number): object[] =>
    Array.from({ length: depth }, (_, i) => ({ id: i === 0 ? 'root' : `c${i}`, component: 'Column', children: i < depth - 1 ? [`c${i + 1}`] : ['t'] }))
  const deep = {
    type: 'a2ui',
    kind: 'result',
    surfaceId: 's',
    messages: [{ version: 'v0.9.1', updateComponents: { surfaceId: 's', components: [...nested(4), { id: 't', component: 'Text', text: 'hi' }] } }],
  }
  const view = surfaceView(input('todo', cardOfFrame(deep)))
  expect(view.nodes.map((n) => n.type)).toEqual(['Column', 'Column', 'Column', 'Unsupported'])
})

test('an image, video or audio draws only from push-be over https; any other source leaves the node empty', () => {
  const PUSH = 'https://push-be.youngjoon568.workers.dev/api/v1/files/f1'
  const mediaOf = (url: string, posterUrl = '') => {
    const components = [
      { id: 'root', component: 'Column', children: ['i', 'v', 'a'] },
      { id: 'i', component: 'Image', url },
      { id: 'v', component: 'Video', url, posterUrl },
      { id: 'a', component: 'AudioPlayer', url },
    ]
    const frame = { type: 'a2ui', kind: 'result', surfaceId: 's', messages: [{ version: 'v0.9.1', updateComponents: { surfaceId: 's', components } }] }
    return surfaceView(input('todo', cardOfFrame(frame)))
      .nodes.filter((n) => n.type !== 'Column')
      .map((n) => n.media)
  }
  expect(mediaOf(PUSH, PUSH).map((m) => m.map((x) => [x.url, x.poster]))).toEqual([[[PUSH, '']], [[PUSH, PUSH]], [[PUSH, '']]])
  expect(mediaOf(PUSH, 'https://tracker.example/p.gif')[1]?.[0]?.poster).toBe('')
  expect(mediaOf('http://127.0.0.1:8787/api/v1/files/f1')[0]).toEqual([])
  for (const url of [
    'https://tracker.example/p.gif',
    'http://push-be.youngjoon568.workers.dev/f',
    '//push-be.youngjoon568.workers.dev/f',
    'file:///etc/hosts',
    '',
  ])
    expect(mediaOf(url)).toEqual([[], [], []])
})

test('a card draws its Korean words whole, while what it sends, types or picks keeps the server words', () => {
  for (const version of A2UI_VERSIONS)
    for (const name of FIXTURE_NAMES) {
      const nodes = surfaceView(input(name, {}, version)).nodes
      const sent = nodes.flatMap((n) => [
        ...n.button.map((b) => b.press),
        ...n.choice.flatMap((c) => [...c.questions.flatMap((q) => q.options.flatMap((o) => [o.press, o.changePress])), ...c.submit.map((s) => s.press)]),
        ...n.document.flatMap((d) => [...d.open, ...d.share, ...d.actions.map((a) => a.press)]),
        ...n.diff.flatMap((d) => d.review),
      ])
      const values = nodes.flatMap((n) => [...n.field.map((f) => f.value), ...n.picker.flatMap((p) => p.options.map((o) => o.value))])
      expect(JSON.stringify([sent, values]).includes(WORD_JOINER)).toBe(false)
      for (const n of nodes) for (const t of n.text) expect(t.text).toBe(keepHangulWords(t.text.replaceAll(WORD_JOINER, '')))
    }
  const save = node(surfaceView(input('result-save-failed')).nodes, 'PushDocument').document[0]
  expect(save?.title).toBe(keepHangulWords('내 서류에 저장하지 못했어요. 네트워크를 확인해 주세요.'))
})

test("a button's name is its words, image descriptions and icon names, so an icon-only button has one", () => {
  const components = [
    { id: 'root', component: 'Column', children: ['b1', 'b2'] },
    { id: 'b1', component: 'Button', child: 'ic', action: { event: { name: 'share' } } },
    { id: 'ic', component: 'Icon', name: 'share' },
    { id: 'b2', component: 'Button', child: 'row', action: { event: { name: 'open' } } },
    { id: 'row', component: 'Row', children: ['img', 'tx'] },
    { id: 'img', component: 'Image', url: 'https://push-be.youngjoon568.workers.dev/api/v1/files/f1', description: '로고' },
    { id: 'tx', component: 'Text', text: '열기' },
  ]
  const frame = { type: 'a2ui', kind: 'result', surfaceId: 's', messages: [{ version: 'v0.9.1', updateComponents: { surfaceId: 's', components } }] }
  const labels = surfaceView(input('todo', cardOfFrame(frame))).nodes.flatMap((n) => n.button.map((b) => b.label))
  expect(labels).toEqual(['공유', '로고 열기'].map(keepHangulWords))
})

test('a field is named by its label, else by its placeholder; a date or time field without a label by what it asks for', () => {
  const components = [
    { id: 'root', component: 'Column', children: ['a', 'b', 'c', 'd', 'e'] },
    { id: 'a', component: 'TextField', label: '회사', value: { path: '/a' } },
    { id: 'b', component: 'TextField', label: '', placeholder: '메모를 남겨 주세요', value: { path: '/b' } },
    { id: 'c', component: 'DateTimeInput', label: '', enableDate: true, value: { path: '/c' } },
    { id: 'd', component: 'DateTimeInput', label: '', enableTime: true, value: { path: '/d' } },
    { id: 'e', component: 'DateTimeInput', label: '면접일', enableDate: true, enableTime: true, value: { path: '/e' } },
  ]
  const frame = { type: 'a2ui', kind: 'result', surfaceId: 's', messages: [{ version: 'v0.9.1', updateComponents: { surfaceId: 's', components } }] }
  const names = surfaceView(input('todo', cardOfFrame(frame))).nodes.flatMap((n) => n.field.map((f) => f.name))
  expect(names).toEqual(['회사', '메모를 남겨 주세요', '날짜', '시간', '면접일'].map(keepHangulWords))
})
