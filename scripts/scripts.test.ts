import { expect, test } from 'bun:test'
import { pinnedCommit } from './exact-checkout'
import { pickTypes } from './sync-contract'
import { formaBody, mobilePairs, stylesBody } from './sync-tokens'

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

test('design tokens become forma colors and Contract styles', () => {
  const tokens = {
    colors: {
      light: { ac: '#5B4CF0', bg: '#FFFFFF', red: '#C9302C', pop: '0 8px 28px rgba(0,0,0,.1)' },
      dark: { ac: '#6B5BFA', bg: '#0F1012', red: '#C9302C', pop: 'x' },
    },
    typography: { h1: { fontSize: 26, lineHeight: 36, fontWeight: 800, letterSpacing: -0.03 } },
    radius: { card: 20 },
  }
  const mobile = mobilePairs("export const bubbleFill = { light: '#E1E4E8', dark: palette.dark.bg } as const", tokens.colors.dark)
  expect(formaBody(tokens, mobile).split('\n')).toEqual([
    'forma push',
    '',
    'theme',
    '  AccentColor = light-dark(#5B4CF0, #6B5BFA)',
    '  push.ac = light-dark(#5B4CF0, #6B5BFA)',
    '  push.bg = light-dark(#FFFFFF, #0F1012)',
    '  push.red = #C9302C  scheme=fixed',
    '  push.bubbleFill = light-dark(#E1E4E8, #0F1012)',
    '',
  ])
  expect(stylesBody(tokens)).toBe('style h1\n  font-size=26 line-height="36px" font-weight=800 letter-spacing=-0.78\n\nstyle radiusCard\n  border-radius=20\n')
})
