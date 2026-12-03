import { expect, test } from 'bun:test'
import type { BotDetail } from '../../data/api/contract/bot-contract'
import { headerOf } from './header'

test("the header pill is named as fo-mobile's profileLabel: the spoken name, then 프로필 보기", () => {
  const bot = (displayName: string, kind: string) => ({ displayName, kind, color: 'teal', posting: null }) as unknown as BotDetail
  expect(headerOf(bot('모아페이', 'company')).profileLabel).toBe('모아페이 Bot 프로필 보기')
  expect(headerOf(bot('Push Bot', 'push')).profileLabel).toBe('Push Bot 프로필 보기')
})
