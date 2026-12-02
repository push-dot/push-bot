import type { BotColor } from '../../data/api/contract/bot-contract'
import type { BotRow } from './bot'
import { MASCOT_LABEL, MASCOT_SPOKEN } from './copy'
import { type Palette, paletteOf } from './palette'

// What a Bot write shows before its reply, the same edits as fo-mobile src/features/bots/api/hooks.ts (writeBot, revoke, schedule edits).

export type BotEdit =
  | { kind: 'patch'; id: string; muted: boolean | null; color: BotColor | null }
  | { kind: 'read'; id: string }
  | { kind: 'delete'; id: string }

type Row = Omit<BotRow, 'mascot'> & { mascot: string }

export type HomeShown = {
  push: Row
  companies: Row[]
  companyNames: string[]
  existing: { postingId: string; botId: string }[]
}

export type ProfileShown = Palette & {
  id: string
  push: boolean
  muted: boolean
  colorName: string
  sites: { host: string }[]
}

const editRow = (row: Row, edit: BotEdit): Row => {
  if (row.id !== edit.id) return row
  if (edit.kind === 'patch') return { ...row, muted: edit.muted ?? row.muted, ...(edit.color && !row.push ? paletteOf(edit.color) : {}) }
  if (edit.kind === 'read' && row.unreadDot) {
    const [from, to] = row.push ? [MASCOT_LABEL.done, MASCOT_LABEL.idle] : [MASCOT_SPOKEN.done, MASCOT_SPOKEN.idle]
    return { ...row, unreadDot: false, mascot: 'idle', a11y: row.a11y.replace(from, to) }
  }
  return row
}

export const editHome = <T extends HomeShown>(home: T, edits: readonly BotEdit[]): T => {
  let shown = home
  for (const edit of edits) {
    const companies = edit.kind === 'delete' ? shown.companies.filter((r) => r.id !== edit.id) : shown.companies.map((r) => editRow(r, edit))
    const gone =
      edit.kind === 'delete' ? { companyNames: [...new Set(companies.map((r) => r.name))], existing: shown.existing.filter((e) => e.botId !== edit.id) } : {}
    shown = { ...shown, push: editRow(shown.push, edit), companies, ...gone }
  }
  return shown
}

export const editProfile = <T extends ProfileShown>(profile: T, edits: readonly BotEdit[]): T => {
  let shown = profile
  for (const edit of edits) {
    if (edit.kind !== 'patch' || edit.id !== shown.id) continue
    const color = edit.color && !shown.push ? { colorName: edit.color, ...paletteOf(edit.color) } : {}
    shown = { ...shown, muted: edit.muted ?? shown.muted, ...color }
  }
  return shown
}

export const withoutSite = <T extends ProfileShown>(profile: T, host: string): T => ({ ...profile, sites: profile.sites.filter((s) => s.host !== host) })

export const toggled = <T extends { id: string; enabled: boolean }>(rows: readonly T[], id: string, enabled: boolean): T[] =>
  rows.map((r) => (r.id === id ? { ...r, enabled } : r))

export const withoutRow = <T extends { id: string }>(rows: readonly T[], id: string): T[] => rows.filter((r) => r.id !== id)
