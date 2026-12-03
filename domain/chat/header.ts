import type { BotDetail } from '../../data/api/contract/bot-contract'
import { colorOf, type Palette, paletteOf } from '../bots/palette'
import { keepHangulWords } from '../text'

// fo-mobile features/chat utils/bot-copy.ts and bot-color.ts (9d2047a4): the header pill's name and mascot, the composer's placeholder.
export type ChatHeader = Palette & {
  name: string
  kind: string
  profileLabel: string
  placeholder: string
  clearTitle: string
  deleteTitle: string
  greeting: string
}

const NAME_SUFFIX = /(?:봇|Bot)$/

export const spokenName = (name: string) => (NAME_SUFFIX.test(name) ? name : `${name} Bot`)

const PUSH_GREETING = '안녕하세요. Push Bot이에요. 공고 찾기부터 서류, 지원까지 함께 챙길게요. 무엇부터 할까요?'

// fo-mobile onboardingGreeting: the first bubble of an empty chat.
export const greetingOf = (bot: BotDetail) =>
  bot.kind === 'push'
    ? PUSH_GREETING
    : `안녕하세요. ${spokenName(bot.displayName)}이에요. ${bot.posting?.title ? `${bot.posting.title} 공고를 기준으로 서류를 챙길게요. ` : ''}무엇부터 할까요?`

export const headerOf = (bot: BotDetail): ChatHeader => ({
  name: bot.displayName,
  kind: bot.kind,
  ...paletteOf(bot.kind === 'company' ? colorOf(bot.color) : 'push'),
  // fo-mobile profileLabel: the header pill's name for VoiceOver.
  profileLabel: `${spokenName(bot.displayName)} 프로필 보기`,
  placeholder: `${spokenName(bot.displayName)}에게 물어보기`,
  clearTitle: `${spokenName(bot.displayName)}과 나눈 대화를 지울까요?`,
  deleteTitle: `${spokenName(bot.displayName)}을 삭제할까요?`,
  // Drawn as the first bubble, so its Korean words are kept whole like a Bot answer's.
  greeting: keepHangulWords(greetingOf(bot)),
})
