import type { MascotColorName, MascotPalette, Weight } from './types'

export const THEME_STORAGE_KEY = 'push.theme'
export const THEME_KEYS = ['light', 'dark', 'system'] as const

export const HIT_TARGET = 48

export const ANDROID_TAB_BAR_HEIGHT = 80

export const SELECTED_RING_WIDTH = 1.5

export const NATIVE_FONTS: Record<Weight, string> = {
  '400': 'NotoSansKR-Regular',
  '500': 'NotoSansKR-Medium',
  '600': 'NotoSansKR-SemiBold',
  '700': 'NotoSansKR-Bold',
  '800': 'NotoSansKR-ExtraBold',
}

export const MASCOT_COLORS = ['teal', 'sky', 'blue', 'violet', 'pink', 'red', 'coral', 'amber', 'green', 'brown', 'gray'] as const

export const MASCOT_PALETTES: Record<MascotColorName, MascotPalette> = {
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

export const PUSH_BOT_PALETTE: Record<'light' | 'dark', MascotPalette> = {
  light: { body: '#16191D', foldDark: '#D9DDE2', foldLight: '#4B525C' },
  dark: { body: '#FFFFFF', foldDark: '#33373E', foldLight: '#C2C7CE' },
}

export const MASCOT_FACE = { eye: '#5B4CF0', pupil: '#FFFFFF', mouth: '#5B4CF0' } as const

export const HEX_CHANNEL = { radix: 16, width: 2 } as const
