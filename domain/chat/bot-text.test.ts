import { expect, test } from 'bun:test'
import { partsOf, splitBotText } from './bot-text'

const routes = (text: string) => splitBotText(text).flatMap((b) => [b.route, ...b.lines.flatMap((l) => l.parts.map((p) => p.route))].filter(Boolean))

test('an app path in a reply is a link, inline and on its own line', () => {
  expect(partsOf('[공고](/postings/p1) 보기')).toEqual([
    { text: '공고', bold: false, route: '/postings/p1', mark: 0 },
    { text: ' 보기', bold: false, route: '', mark: 0 },
  ])
  expect(routes('[지원함](/applications) 열기\n> [자료함](/materials)')).toEqual(['/applications', '/materials'])
})

test('a protocol-relative or backslash path is another site, so it stays plain text', () => {
  for (const to of ['//evil.com/x', '/\\evil.com/x']) {
    expect(routes(`[로그인](${to})\n> [로그인](${to})\n본문 [로그인](${to}) 끝`)).toEqual([])
    expect(
      partsOf(`[로그인](${to})`)
        .map((p) => p.text)
        .join(''),
    ).toBe(`[로그인](${to})`)
  }
})
