import { expect, test } from 'bun:test'
import { keepHangulWords, WORD_JOINER } from './text'

test('a Korean word breaks only at its spaces', () => {
  expect(keepHangulWords('이용 절차를 정합니다.')).toBe(['이', '용 절', '차', '를 정', '합', '니', '다', '.'].join(WORD_JOINER))
})

test('Latin runs and spaces stay as they were', () => {
  expect(keepHangulWords('see https://push.app/x now')).toBe('see https://push.app/x now')
  expect(keepHangulWords('Push서비스')).toBe(['Push', '서', '비', '스'].join(WORD_JOINER))
})
