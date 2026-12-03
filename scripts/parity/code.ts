// The code half of the parity report: every pair in SCREENS, fo-mobile value against push-bot value.
import { canonFo, canonPb, diff, type Row, TEXT_KEYS } from './compare'
import { type Fo, foElement } from './fo'
import { createPb } from './pb'
import type { Screen } from './screens'

export type PairResult = { name: string; fo: string; pb: string; rows: Row[]; unresolved: string[]; error?: string }
export type CodeResult = { key: string; title: string; pairs: PairResult[]; compared: number; same: number }

export const runCode = (fo: Fo, root: string, screens: Screen[]): CodeResult[] => {
  const pb = createPb(root)
  return screens.map((screen) => {
    const pairs = screen.pairs.map((pair): PairResult => {
      try {
        const f = foElement(fo, pair.fo)
        const p = pb.element(pair.pb)
        const foValues = canonFo(f.values, pair.props)
        const pbValues = canonPb(p.values, pair.props)
        // A fo-mobile box without type set is the box around the words; push-bot often puts both on one text line.
        if (foValues.fontSize === undefined) for (const k of TEXT_KEYS) delete pbValues[k]
        // Unistyles `variants` set more keys by props the reader does not know.
        const foOpen = Object.keys(f.values).some((k) => k.startsWith('...') || k === 'variants')
        const rows = diff(foValues, pbValues, { inherit: f.tag === 'Text' ? pb.colors['push.t1'] : undefined, foOpen })
        return { name: pair.name, fo: `${f.file}:${f.line}`, pb: `${p.file}:${p.line}`, rows, unresolved: f.unresolved }
      } catch (error) {
        return { name: pair.name, fo: pair.fo.file, pb: pair.pb.file, rows: [], unresolved: [], error: String(error) }
      }
    })
    const rows = pairs.flatMap((p) => p.rows).filter((r) => r.verdict !== 'unknown')
    return { key: screen.key, title: screen.title, pairs, compared: rows.length, same: rows.filter((r) => r.verdict === 'same').length }
  })
}
