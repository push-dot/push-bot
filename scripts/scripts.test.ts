import { expect, test } from 'bun:test'
import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { parseData } from '../domain/chat'
import { lateChildren } from './check-late-children'
import { pinnedCommit, withLock } from './exact-checkout'
import { ANSWER, turnFrames } from './gate/stream-proxy'
import { RUSTUP_HINT, rustupEnv } from './lib/rustup'
import { pickTypes } from './sync-contract'
import { legalDocument } from './sync-legal'
import { formaBody, shadowLines, stylesBody, tracking } from './sync-tokens'

test('the pinned Exact commit is read from the generated launcher', () => {
  expect(pinnedCommit(`const seed = "../exact";\nconst commit = "${'a'.repeat(40)}";\n`)).toBe('a'.repeat(40))
  expect(() => pinnedCommit('const commit = "main";')).toThrow()
})

test('picking types keeps their doc comments, their continuation lines and the imports they use', () => {
  const source = [
    "import type { A2uiFrame } from './a2ui'",
    "import type { Unused } from './other'",
    '',
    "export type Keep = 'a' | 'b'",
    '/** The frames. */',
    'export type Frames = (',
    '  | A2uiFrame',
    ') & { seq?: number }',
    "export type Drop = 'c'",
  ].join('\n')
  expect(pickTypes(source, ['Keep', 'Frames'])).toBe(
    [
      "import type { A2uiFrame } from './a2ui'",
      '',
      "export type Keep = 'a' | 'b'",
      '',
      '/** The frames. */',
      'export type Frames = (',
      '  | A2uiFrame',
      ') & { seq?: number }',
      '',
    ].join('\n'),
  )
})

test('design tokens become forma colors, lengths, shadows and Contract styles', () => {
  const tokens = {
    colors: {
      light: { ac: '#5B4CF0', bg: '#FFFFFF', red: '#C9302C', line: '#EBEDF0', toastShadow: '0 12px 30px rgba(0,0,0,.2)' },
      dark: { ac: '#6B5BFA', bg: '#0F1012', red: '#C9302C', line: '#2A2D33', toastShadow: '0 12px 30px rgba(0,0,0,.5),0 0 0 1px rgba(255,255,255,.08)' },
    },
    typography: { h1: { fontSize: 26, lineHeight: 36, fontWeight: 800, letterSpacing: -0.03 } },
    largeText: { h1: { fontSize: 34, lineHeight: 44 } },
    spacing: { 1: 4 },
    radius: { card: 20 },
    shadows: { light: { pop: '0 8px 28px rgba(22,25,29,.10)' }, dark: { pop: '0 8px 28px rgba(0,0,0,.5)' } },
  }
  const mobile = [
    "export const bubbleFill = { light: '#E1E4E8', dark: palette.dark.bg } as const",
    "export const scrimPill = 'rgba(28,28,30,.72)'",
    "export const paperShadow = { ring: 'rgba(0,0,0,0.06) 0px 0px 0px 1px' } as const",
  ].join('\n')
  const chat = `export const COMPOSER_ATTACHMENT_SHADOW = (line: string) => \`0 0 0 1px \${line}, 0 4px 14px rgba(0,0,0,.06)\``
  expect(formaBody(tokens, mobile, chat).split('\n')).toEqual([
    'forma push',
    '',
    'theme',
    '  AccentColor = light-dark(#5B4CF0, #6B5BFA)',
    '  push.ac = light-dark(#5B4CF0, #6B5BFA)',
    '  push.bg = light-dark(#FFFFFF, #0F1012)',
    '  push.red = #C9302C  scheme=fixed',
    '  push.line = light-dark(#EBEDF0, #2A2D33)',
    '  push.bubbleFill = light-dark(#E1E4E8, #0F1012)',
    '  push.scrimPill = rgba(28,28,30,.72)  scheme=fixed',
    '  push.sp1: length = 4px',
    '  push.shadow.pop.c0 = light-dark(rgba(22,25,29,.10), rgba(0,0,0,.5))',
    '  push.shadow.pop: box-shadow = 0 8px 28px push.shadow.pop.c0',
    '  push.shadow.toast.c0 = light-dark(rgba(0,0,0,.2), rgba(0,0,0,.5))',
    '  push.shadow.toast.c1 = light-dark(transparent, rgba(255,255,255,.08))',
    '  push.shadow.toast: box-shadow = 0 12px 30px push.shadow.toast.c0, 0 0 0 1px push.shadow.toast.c1',
    '  push.shadow.paperRing: box-shadow = 0px 0px 0px 1px rgba(0,0,0,0.06)',
    '  push.shadow.composerAttachment.c0 = light-dark(#EBEDF0, #2A2D33)',
    '  push.shadow.composerAttachment: box-shadow = 0 0 0 1px push.shadow.composerAttachment.c0, 0 4px 14px rgba(0,0,0,.06)',
    '',
  ])
  expect(stylesBody(tokens)).toBe(
    'style h1\n  font-size=26 line-height="36px" font-weight=800 letter-spacing=-0.78\n\nstyle h1Large\n  font-size=34 line-height="44px" font-weight=800 letter-spacing=-1.02\n\nstyle radiusCard\n  border-radius=20\n',
  )
})

test('type under 16px takes fo-mobile iOS tracking on top of its em spacing', () => {
  expect(tracking(16, -0.02)).toBe(-0.32)
  expect(tracking(12, -0.02)).toBe(-0.31)
  expect(tracking(13, -0.02)).toBe(-0.32)
  expect(tracking(11, -0.02)).toBe(-0.3)
  expect(tracking(12.5, -0.02)).toBe(-0.32)
  expect(tracking(14, -0.02)).toBe(-0.32)
  expect(tracking(26, -0.03)).toBe(-0.78)
})

test('shadows whose shape changes between light and dark split into two tokens', () => {
  expect(shadowLines('push.shadow.popWeb', '0 12px 40px rgba(16,24,40,.14)', '0 16px 48px rgba(0,0,0,.55)')).toEqual([
    '  push.shadow.popWebLight: box-shadow = 0 12px 40px rgba(16,24,40,.14)',
    '  push.shadow.popWebDark: box-shadow = 0 16px 48px rgba(0,0,0,.55)',
  ])
})

test('the install lock is released after work and taken over from a dead holder', () => {
  const lock = join(mkdtempSync(join(tmpdir(), 'exact-lock-')), '.lock')
  expect(withLock(lock, () => 'first')).toBe('first')
  mkdirSync(lock)
  writeFileSync(join(lock, 'pid'), '999999')
  expect(withLock(lock, () => 'after a crash')).toBe('after a crash')
  expect(() =>
    withLock(lock, () => {
      throw new Error('boom')
    }),
  ).toThrow('boom')
  expect(withLock(lock, () => 'released on error')).toBe('released on error')
})

test('a legal document splits into title, effective line and whole blocks', () => {
  const md = '# 약관\n\n시행일 2026년 1월 1일 · 버전 1.0\n\n## 제1조\n\n본문\n\n1. 하나\n2. 둘\n'
  expect(legalDocument(md)).toEqual({ title: '약관', effective: '시행일 2026년 1월 1일 · 버전 1.0', blocks: ['## 제1조', '본문', '1. 하나\n2. 둘'] })
})

test('a bare bun install without the Exact checkout stops with the setup hint', () => {
  const dir = mkdtempSync(join(tmpdir(), 'no-checkout-'))
  mkdirSync(join(dir, 'scripts/lib'), { recursive: true })
  copyFileSync(join(import.meta.dir, 'exact-checkout.ts'), join(dir, 'scripts/exact-checkout.ts'))
  copyFileSync(join(import.meta.dir, 'lib/rustup.ts'), join(dir, 'scripts/lib/rustup.ts'))
  const result = spawnSync(process.execPath, ['scripts/exact-checkout.ts', 'check'], { cwd: dir, encoding: 'utf8' })
  expect(result.status).toBe(1)
  expect(result.stderr).toContain('bun run setup')
})

test('the gate proxy frames a turn as push-be does: the chat parser reads every frame and the tokens join back to the answer', () => {
  const frames = turnFrames('t1', ANSWER, 3)
  const events = frames.map((f) => parseData(JSON.stringify(f)))
  expect(events.map((e) => e?.type)).toEqual(['status', 'status', ...Array(Math.ceil(ANSWER.length / 3)).fill('token'), 'done'])
  expect(events.flatMap((e) => (e?.type === 'token' ? [e.text] : [])).join('')).toBe(ANSWER)
  expect(frames.map((f) => f.seq)).toEqual(frames.map((_, i) => 1000 + i))
})

test("rustup's cargo goes first on PATH, ahead of a Homebrew cargo, in either PATH order", () => {
  const has = new Set(['/h/.cargo/bin/rustup', '/h/.cargo/bin/cargo', '/opt/homebrew/bin/cargo'])
  const exists = (file: string) => has.has(file)
  for (const path of ['/opt/homebrew/bin:/h/.cargo/bin:/usr/bin', '/h/.cargo/bin:/opt/homebrew/bin:/usr/bin', '/opt/homebrew/bin:/usr/bin']) {
    expect(rustupEnv({ HOME: '/h', PATH: path }, exists, () => true).PATH?.split(':')).toEqual([
      '/h/.cargo/bin',
      ...path.split(':').filter((dir) => dir !== '/h/.cargo/bin'),
    ])
  }
  expect(rustupEnv({ HOME: '/x', CARGO_HOME: '/h/.cargo', PATH: '/usr/bin' }, exists, () => true).PATH).toBe('/h/.cargo/bin:/usr/bin')
})

test('without rustup the build stops with the install hint instead of a nightly error', () => {
  expect(() =>
    rustupEnv(
      { HOME: '/h', PATH: '/opt/homebrew/bin' },
      (file) => file === '/opt/homebrew/bin/cargo',
      () => true,
    ),
  ).toThrow(RUSTUP_HINT)
})

test("a rustup next to a different cargo (Homebrew) is not taken for rustup's proxy", () => {
  const exists = () => true
  expect(() => rustupEnv({ HOME: '/h', PATH: '/opt/homebrew/bin' }, exists, () => false)).toThrow(RUSTUP_HINT)
})

test('a painted box whose first child is a loop or a branch is flagged; an unpainted inner column is not', () => {
  const bubble = (attrs: string, body: string) => `component B\n  view\n    column ${attrs}\n${body}`
  const loop = '      for b in bs key=b.id\n        text b.t\n'
  expect(lateChildren(bubble('border-radius=20 border-bottom-left-radius=6 background-color="push.fill"', loop), 'b')).toEqual([
    'b:3: a box with two corner radii gets its first child late (for)',
  ])
  expect(
    lateChildren(bubble('border-radius=20 background-color="push.card" box-shadow="push.shadow.card"', '      // why\n      if x\n        text a\n'), 'b'),
  ).toHaveLength(1)
  expect(lateChildren(bubble('background-image="linear-gradient(red, blue)"', loop), 'b')).toHaveLength(1)
  // One radius, a border, no shadow, a fixed first child, or the loop moved into an unpainted column: no layer under it.
  expect(lateChildren(bubble('border-radius=20 background-color="push.fill"', loop), 'b')).toEqual([])
  expect(lateChildren(bubble('background-color="push.card" box-shadow="push.shadow.card" border="1px solid push.line"', loop), 'b')).toEqual([])
  expect(lateChildren(bubble('background-color="push.card" box-shadow="none"', loop), 'b')).toEqual([])
  expect(lateChildren(bubble('border-radius=20 border-bottom-left-radius=6 background-color="push.fill"', `      text "title"\n${loop}`), 'b')).toEqual([])
  expect(
    lateChildren(
      bubble(
        'border-radius=20 border-bottom-left-radius=6 background-color="push.fill"',
        '      column gap=6\n        for b in bs key=b.id\n          text b.t\n',
      ),
      'b',
    ),
  ).toEqual([])
})
