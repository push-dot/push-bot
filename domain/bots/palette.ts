import type { BotColor } from '../../data/api/contract/bot-contract'

// Copied from fo-mobile src/theme/constants.ts (9d2047a4) MASCOT_PALETTES. Bot colors are data, not theme tokens.
export type Palette = { body: string; foldDark: string; foldLight: string }

export const BOT_COLORS = ['teal', 'sky', 'blue', 'violet', 'pink', 'red', 'coral', 'amber', 'green', 'brown', 'gray'] as const satisfies readonly BotColor[]

const PALETTES: Record<BotColor, Palette> = {
  teal: { body: '#2BB5A0', foldDark: '#1B7063', foldLight: '#95DAD0' },
  sky: { body: '#5BC0EB', foldDark: '#387792', foldLight: '#ADE0F5' },
  blue: { body: '#3B82F6', foldDark: '#255199', foldLight: '#9DC0FA' },
  violet: { body: '#8B6FE8', foldDark: '#564590', foldLight: '#C5B7F4' },
  pink: { body: '#F06595', foldDark: '#953F5C', foldLight: '#F8B2CA' },
  red: { body: '#E5484D', foldDark: '#8E2D30', foldLight: '#F2A4A6' },
  coral: { body: '#F2704E', foldDark: '#964530', foldLight: '#F8B8A6' },
  amber: { body: '#E0A040', foldDark: '#8B6328', foldLight: '#F0D0A0' },
  green: { body: '#7FB069', foldDark: '#4F6D41', foldLight: '#BFD8B4' },
  brown: { body: '#8A6A4E', foldDark: '#564230', foldLight: '#C4B4A6' },
  gray: { body: '#7A818B', foldDark: '#4C5056', foldLight: '#BCC0C5' },
}

// The Push Bot follows the theme: app.forma tokens stand in for fo-mobile's PUSH_BOT_PALETTE light/dark pair.
const PUSH_PALETTE: Palette = { body: 'push.t1', foldDark: 'push.fill2', foldLight: 'push.t2' }

export const paletteOf = (color: BotColor | 'push'): Palette => (color === 'push' ? PUSH_PALETTE : PALETTES[color])

export const colorOf = (color: BotColor | null): BotColor => (color !== null && (BOT_COLORS as readonly string[]).includes(color) ? color : 'gray')
