import { expect, test } from 'bun:test'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { a2uiSources } from '../../components/a2ui/sources'
import { A2UI_VERSIONS } from '../../domain/a2ui/constants'
import { cardOfFrame, FIXTURE_NAMES, rawFixture } from '../a2ui-fixtures'

const FIXTURE = resolve(import.meta.dir, '../../data/src/a2ui/fixtures/parity.json')
const V1 = join(import.meta.dir, '../../domain/a2ui/fixtures/v1.0')

type Call = { source: keyof typeof a2uiSources; args: unknown[] }

const EDITS = [
  { path: '/x', kind: 'string', value: 'a' },
  { path: '/n', kind: 'number', value: '3' },
  { path: '/open', kind: 'boolean', value: 'false' },
  { path: '/picked', kind: 'json', value: '["a"]' },
]

const cards = A2UI_VERSIONS.flatMap((version) =>
  FIXTURE_NAMES.filter((name) => version === 'v0.9.1' || existsSync(join(V1, `${name}.json`))).map((name) => ({
    name: `${version}/${name}`,
    card: cardOfFrame(rawFixture(name, version)),
  })),
)

const calls: { name: string; call: Call }[] = [
  ...cards.flatMap(({ name, card }) => [
    { name: `${name} open`, call: { source: 'a2uiView' as const, args: [card.surfaceId, card.kind, card.messages, [], true, false, ''] } },
    {
      name: `${name} answered busy`,
      call: { source: 'a2uiView' as const, args: [card.surfaceId, card.kind, card.messages, EDITS, false, true, card.surfaceId] },
    },
    { name: `${name} picked`, call: { source: 'a2uiPreviewAnswered' as const, args: [card.surfaceId, card.messages, ['a', 'b']] } },
  ]),
  { name: 'not json', call: { source: 'a2uiView', args: ['s', 'approval', 'not json', [], true, false, ''] } },
  { name: 'no messages', call: { source: 'a2uiView', args: ['s', 'approval', '[]', [], true, false, ''] } },
  { name: 'empty surface', call: { source: 'a2uiView', args: ['', '', '', [], false, false, ''] } },
  {
    name: 'unknown component',
    call: {
      source: 'a2uiView',
      args: [
        's',
        'approval',
        JSON.stringify([
          { version: 'v0.9.1', createSurface: { surfaceId: 's', catalogId: 'https://push.app/a2ui/catalogs/push/v1/catalog.json' } },
          { version: 'v0.9.1', updateComponents: { surfaceId: 's', components: [{ id: 'root', component: 'Marquee', text: 'hi' }] } },
        ]),
        [],
        true,
        false,
        '',
      ],
    },
  },
  { name: 'frame', call: { source: 'a2uiPreviewFrame', args: [] } },
]

test('the a2ui parity fixture is what the TypeScript a2ui sources answer now (PARITY_RECORD=1 rewrites it)', () => {
  const recorded = JSON.parse(
    JSON.stringify(
      calls.map(({ name, call }) => ({
        name,
        ...call,
        answer: (a2uiSources[call.source] as (args: unknown[]) => unknown)(call.args),
      })),
    ),
  )
  if (process.env.PARITY_RECORD === '1') writeFileSync(FIXTURE, `${JSON.stringify(recorded)}\n`)
  expect(JSON.parse(readFileSync(FIXTURE, 'utf8'))).toEqual(recorded)
})
