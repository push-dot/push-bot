import { describe, expect, test } from 'bun:test'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { check, flatten, pick } from './capture'
import { canonFo, canonPb, diff, px, splitGaps, VIEWPORT_WIDTH } from './compare'
import { Color, createFo, foElement, Raw, themeOf } from './fo'
import { attrsOf, createPb } from './pb'
import { assertLocal } from './sign-in'

const theme = themeOf({
  colors: { light: { t1: '#111111', t3: '#646B75' }, dark: { t1: '#EEEEEE', t3: '#8C939C' } },
  typography: { b2: { fontSize: 15, lineHeight: 22, fontWeight: 400, letterSpacing: -0.02 } },
  radius: { lg: 20 },
})

const files: Record<string, string> = {
  'mobile:src/features/x/constants.ts': `export const ROW = { regular: { size: 16, line: 22, pad: 10 } } as const\nexport const GAP = 4 * 3\n`,
  'mobile:src/features/x/row.tsx': `import { StyleSheet } from 'react-native-unistyles'
import { GAP } from './constants'
const Row = ({ c }) => (
  <View style={styles.box(c)}>
    <Text weight="700" color="t3" style={[styles.name(c), busy && styles.busy]}>x</Text>
  </View>
)
const styles = StyleSheet.create((theme) => ({
  box: (c: Chrome) => ({ gap: GAP, paddingVertical: c.pad, paddingHorizontal: 20, paddingTop: 2, borderRadius: theme.radius.lg, backgroundColor: theme.colors.t1 }),
  name: (c: Chrome) => ({ fontSize: c.size, lineHeight: c.line }),
  busy: { opacity: 0.5 },
}))
`,
  'mobile:src/features/x/ring.ts': `import { Platform } from 'react-native'
export const RING = 1.5
export const ring = (c: Colors) => ({ borderWidth: RING, borderColor: c.t1 })
export const reset = Platform.OS === 'android' ? { padding: 0 } : {}
export const lead = (line: number, os: string = Platform.OS) => {
  if (os !== 'ios') return undefined
  const half = Math.max(0, line - 20) / 2
  return { marginTop: -half }
}
`,
  'mobile:src/features/x/card.tsx': `import { StyleSheet } from 'react-native-unistyles'
import { lead, reset, ring, RING } from './ring'
const Card = ({ on, name, wide }) => {
  const max = useWindowDimensions().width * 0.5
  return (
    <View style={[styles.card(max, wide), on && styles.cardOn]}>
      <WordClampText weight={name ? '800' : '700'} style={styles.label(width || undefined)}>x</WordClampText>
    </View>
  )
}
const styles = StyleSheet.create((theme) => ({
  card: (max: number, wide: boolean) => ({ maxWidth: max, padding: 16 - RING, borderWidth: RING, ...reset, ...lead(24), ...(wide ? { width: max } : null), variants: { size: { small: { gap: 4 }, large: { gap: 8 } } } }),
  cardOn: ring(theme.colors),
  label: (w?: number) => ({ width: w, fontSize: 16 }),
}))
`,
}

const fo = createFo((id) => files[id], theme)
const scope = { c: 'src/features/x/constants.ts#ROW.regular' }

describe('fo-mobile reader', () => {
  test('resolves constants, theme tokens and RN padding precedence', () => {
    const box = foElement(fo, { file: 'src/features/x/row.tsx', style: 'box', scope })
    expect(box.tag).toBe('View')
    const c = canonFo(box.values)
    expect(c).toMatchObject({ gap: 12, paddingTop: 2, paddingBottom: 10, paddingLeft: 20, borderRadius: 20 })
    expect((c.backgroundColor as Color).dark).toBe('#EEEEEE')
  })
  test('applies Text defaults, scales tracking to the overridden size, skips unnamed conditional styles', () => {
    const name = foElement(fo, { file: 'src/features/x/row.tsx', style: 'name', scope })
    expect(name.values).toMatchObject({ fontSize: 16, lineHeight: 22, fontWeight: '700' })
    expect((name.values.color as Color).token).toBe('t3')
    expect(name.values.letterSpacing).toBeCloseTo(-0.32)
    expect(name.values.opacity).toBeUndefined()
  })
})

describe('fo-mobile reader: calls, conditions and what a target gives', () => {
  test('calls arrow functions, takes Platform as iOS, spreads nothing for null, and picks a Unistyles variant', () => {
    const card = foElement(fo, {
      file: 'src/features/x/card.tsx',
      style: ['card', 'cardOn'],
      args: { useWindowDimensions: { width: 400 }, wide: false },
      variants: { size: 'large' },
    })
    expect(card.values).toMatchObject({ maxWidth: 200, padding: 14.5, borderWidth: 1.5, marginTop: -2, gap: 8 })
    expect((card.values.borderColor as Color).token).toBe('t1')
    expect(Object.keys(card.values).some((k) => k.startsWith('...') || k === 'variants' || k === 'width')).toBe(false)
  })
  test('reads a ternary by what the target gives, `||` and an undefined prop, and a WordClampText as Text', () => {
    const label = foElement(fo, { file: 'src/features/x/card.tsx', style: 'label', args: { name: '모아페이', width: 0 } })
    expect(label.tag).toBe('WordClampText')
    expect(label.values).toMatchObject({ fontWeight: '800', fontSize: 16 })
    expect(label.values.width).toBeUndefined()
    expect(foElement(fo, { file: 'src/features/x/card.tsx', style: 'label' }).values.fontWeight).toBeInstanceOf(Raw)
  })
})

describe('push-bot reader', () => {
  test('reads a view line with a class style and app.forma colors', () => {
    const root = mkdtempSync(join(tmpdir(), 'parity-'))
    writeFileSync(join(root, 'app.forma'), 'forma push\n\ntheme\n  push.t3 = light-dark(#646B75, #8C939C)\n')
    mkdirSync(join(root, 'theme'))
    writeFileSync(join(root, 'theme/tokens.contract'), 'style c2\n  font-size=12 line-height="16px" font-weight=400 letter-spacing=-0.24\n')
    writeFileSync(join(root, 'a.contract'), '  view\n    text row.time color="push.t3" class=c2 padding="2px 4px"\n')
    const el = createPb(root).element({ file: 'a.contract', find: 'text row.time' })
    expect(el.line).toBe(2)
    const c = canonPb(el.values)
    expect(c).toMatchObject({ fontSize: 12, lineHeight: 16, paddingTop: 2, paddingRight: 4, paddingLeft: 4 })
    expect((c.color as Color).light).toBe('#646B75')
  })
  test('takes the branch a condition is given, a data value by its text, and a border color from the shorthand', () => {
    const root = mkdtempSync(join(tmpdir(), 'parity-'))
    writeFileSync(join(root, 'app.forma'), 'forma push\n\ntheme\n  push.ac = light-dark(#5B4CF0, #6B5BFA)\n')
    mkdirSync(join(root, 'theme'))
    writeFileSync(join(root, 'theme/tokens.contract'), '')
    writeFileSync(join(root, 'a.contract'), '    column padding=(i == 0 ? "8px 24px" : "22px 24px") background-color=s.body border="2px solid push.ac"\n')
    const pb = createPb(root)
    const el = pb.element({ file: 'a.contract', find: 'column', when: { 'i == 0': false }, data: { 's.body': '#2BB5A0' } })
    expect(canonPb(el.values)).toMatchObject({ paddingTop: 22, paddingLeft: 24, borderWidth: 2 })
    expect((el.values['background-color'] as Color).light).toBe('#2BB5A0')
    expect((el.values['border-color'] as Color).token).toBe('push.ac')
    expect(pb.element({ file: 'a.contract', find: 'column' }).values.padding).toBeInstanceOf(Raw)
  })
  test('keeps quoted values with spaces and call arguments whole', () => {
    expect(attrsOf('row padding="10px 20px" href=path("a", b) gap=7')).toEqual({ padding: '"10px 20px"', href: 'path("a", b)', gap: '7' })
  })
})

describe('compare', () => {
  test('matches colors by value and fills RN/CSS defaults', () => {
    const rows = diff(
      { color: new Color('#646B75', '#8C939C', 't3'), fontSize: 14, paddingTop: 0, letterSpacing: -0.3 },
      { color: new Color('#646b75', '#8C939C', 'push.t3'), fontSize: 14, lineHeight: 20 },
    )
    const by = Object.fromEntries(rows.map((r) => [r.key, r.verdict]))
    expect(by).toEqual({ color: 'same', fontSize: 'same', paddingTop: 'same', letterSpacing: 'diff', lineHeight: 'pb-only' })
  })
  test('keeps unread values as unjudged, and compares a forced-light element by its light color only', () => {
    const open = diff({ fontSize: 15 }, { fontSize: 15, paddingTop: 4 }, { foOpen: true })
    expect(open.map((r) => r.verdict)).toEqual(['same', 'unknown'])
    const paper = diff({ color: new Color('#FFFFFF', '#FFFFFF') }, { color: new Color('#FFFFFF', '#24272C') }, { lightOnly: true })
    expect(paper[0]?.verdict).toBe('same')
  })
  test('reads a border width, and leaves a conditional border unjudged', () => {
    expect(canonPb({ border: '2px solid' }).borderWidth).toBe(2)
    expect(canonPb({ border: new Raw('(on ? "2px solid" : "0px solid")') }).borderWidth).toBeInstanceOf(Raw)
  })
  test('reads rem and a unitless line height', () => {
    expect(canonPb({ 'font-size': '1.5rem', 'line-height': 1.25 })).toEqual({ fontSize: 24, lineHeight: 30 })
  })
  test('works out vw on the compared window and a calc of lengths; a percent stays unjudged against a number', () => {
    expect(px('50vw')).toBeCloseTo(VIEWPORT_WIDTH / 2)
    expect(px('calc(100vw * 1.5)')).toBeCloseTo(VIEWPORT_WIDTH * 1.5)
    expect(px('calc((10px + 2rem) / 2)')).toBeCloseTo(21)
    expect(px('0')).toBe(0)
    expect(px('calc(82% + 30px)')).toBe('calc(82% + 30px)')
    expect(diff({ maxWidth: 300 }, { maxWidth: '88%' })[0]?.verdict).toBe('unknown')
  })
  test('splits gap when one side sets column and row gaps apart', () => {
    const fo = canonFo({ columnGap: 8, rowGap: 4 })
    const pb = canonPb({ gap: 8 })
    splitGaps(fo, pb)
    expect(diff(fo, pb).map((r) => `${r.key}:${r.verdict}`)).toEqual(['columnGap:same', 'rowGap:diff'])
  })
  test('a key judged by hand counts as unjudged with its reason while both values hold, and differs again when one moves', () => {
    const hand = { width: { fo: '없음', pb: '100%', why: 'a button does not stretch' } }
    expect(diff({}, { width: '100%' }, { unjudged: hand })[0]).toMatchObject({ verdict: 'unknown', why: hand.width.why })
    expect(diff({}, { width: '90%' }, { unjudged: hand })[0]).toMatchObject({ verdict: 'diff' })
    expect(diff({ width: 4 }, { width: 4 }, { unjudged: hand })[0]).toMatchObject({ verdict: 'same' })
  })
})

describe('content-box sizes', () => {
  test('adds padding and border to a number so it meets the border-box fo-mobile value', () => {
    const c = canonPb({ width: 232, padding: '10px 14px', border: '1px solid', height: 40, 'max-width': 300, 'padding-bottom': 6 })
    expect(c).toMatchObject({ width: 232 + 28 + 2, height: 40 + 16 + 2, maxWidth: 300 + 28 + 2 })
  })
  test('leaves a size alone with no padding or border, and a zero minimum', () => {
    expect(canonPb({ width: 100, 'min-height': 0, padding: '8px' })).toMatchObject({ width: 116, minHeight: 0 })
    expect(canonPb({ width: 100, height: 20 })).toEqual({ width: 100, height: 20 })
  })
  test('takes a border-box element as it is', () => {
    expect(canonPb({ width: 38, padding: '3px', 'box-sizing': 'border-box' }).width).toBe(38)
  })
  test('keeps a percent or calc with padding unjudged, and a conditional border too', () => {
    const c = canonPb({ width: '80%', 'max-width': 'calc(100% - 40px)', padding: '0 12px' })
    expect(c.width).toBeInstanceOf(Raw)
    expect(c.maxWidth).toBeInstanceOf(Raw)
    expect(canonPb({ height: 40, border: new Raw('(on ? "2px solid" : "0px solid")') }).height).toBeInstanceOf(Raw)
    expect(canonPb({ width: '80%' }).width).toBe('80%')
  })
  test('a 76 row of 56 content plus 10 padding each side no longer differs from fo-mobile 76', () => {
    const rows = diff(canonFo({ minHeight: 76, paddingVertical: 10 }), canonPb({ 'min-height': 56, padding: '10px 0' }))
    expect(rows.find((r) => r.key === 'minHeight')?.verdict).toBe('same')
  })
})

describe('capture check', () => {
  const node = (label: string, x: number, y: number, children: object[] = []) => ({
    AXLabel: label,
    type: 'StaticText',
    frame: { x, y, width: 100, height: 40 },
    children,
  })
  const tree = [
    { frame: { x: 0, y: 0, width: 400, height: 800 }, children: [{ children: [{ children: [node('뒤', 0, 0), node('가', 10, 10), node('나', 200, 10)] }] }] },
  ]
  const screen = { x: 0, y: 0, width: 400, height: 800 }
  test('finds missing, off-screen and overlapping labels', () => {
    const nodes = flatten([
      { ...tree[0], children: [{ children: [{ children: [node('가', 10, 10), node('나', 50, 20), node('다', 380, 10), node('라', 200, 300)] }] }] },
    ])
    const kinds = check(nodes, ['가', '다', '없는 말'], screen).map((f) => `${f.kind}:${f.detail}`)
    expect(kinds).toEqual(['offscreen:다', 'missing:없는 말', 'overlap:가 / 나'])
  })
  test('ignores what a later layer (a sheet) covers', () => {
    const sheet = { children: [node('시트 제목', 10, 400), node('시트 버튼', 10, 500), node('닫기', 300, 400)] }
    const nodes = flatten([{ ...tree[0], children: [{ children: [...(tree[0]?.children[0]?.children ?? []), sheet] }] }])
    expect(check(nodes, ['시트 제목'], screen)).toEqual([])
  })
})

describe('sign-in guard', () => {
  test('allows only local push-be and Postgres', () => {
    expect(() => assertLocal('http://127.0.0.1:8797', 'postgres://push@localhost:5491/push')).not.toThrow()
    expect(() => assertLocal('https://push-be-staging.example.dev', 'postgres://push@127.0.0.1:5491/push')).toThrow()
    expect(() => assertLocal('http://127.0.0.1:8797', 'postgres://push@db.example.com:5432/push')).toThrow()
  })
})

describe('tap target', () => {
  const n = (label: string) => ({ label, type: 'Button', frame: { x: 0, y: 0, width: 10, height: 10 }, leaf: true, layer: 0, inBar: false })
  test('prefers the exact label, then one prefix, and refuses two', () => {
    expect(pick([n('기억, 3개'), n('기억')], '기억')?.label).toBe('기억')
    expect(pick([n('기억, 3개'), n('말투')], '기억')?.label).toBe('기억, 3개')
    expect(() => pick([n('모아페이 Bot, 대기'), n('모아페이 Bot 프로필 보기')], '모아페이 Bot')).toThrow()
  })
})
