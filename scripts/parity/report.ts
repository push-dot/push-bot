// Turns the code and capture results into one HTML page per run, a Markdown digest, and a small SVG for the repo.
import type { CaptureResult } from './capture'
import type { CodeResult } from './code'

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
export const counts = (r: CodeResult) => `일치 ${r.same} · 불일치 ${r.differ} · 판정 불가 ${r.unknown}`
export const NOTE =
  '값 행(요소 × 속성) 수예요. 한쪽이 안 정한 값은 RN·CSS 기본값과 맞춰 셌고, 판정 불가는 코드로 못 읽은 값(부모 폭의 %, 실행 중 측정)과 구조가 달라 손으로 판정한 값(screens.ts `unjudged`, 이유를 함께 적어요)이에요. 화면이 같다는 뜻은 아니에요: 짝을 지은 요소만 셌어요.'

const VERDICT: Record<string, string> = { same: '같음', diff: '다름', 'fo-only': 'fo에만', 'pb-only': 'push-bot에만', unknown: '코드로 못 읽음' }
const verdictOf = (row: { verdict: string; why?: string }) => (row.why ? `손으로 판정: ${row.why}` : (VERDICT[row.verdict] as string))
const KIND: Record<string, string> = { missing: '없음', offscreen: '화면 밖', overlap: '겹침', blank: '거의 빈 화면' }

export type Meta = { foCommit: string; pbCommit: string; when: string; device?: string }

const problems = (c: CaptureResult | undefined) => (c ? c.shots.reduce((n, s) => n + s.findings.length + (s.error ? 1 : 0), 0) : undefined)

export const html = (code: CodeResult[], capture: CaptureResult[], meta: Meta) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const summary = code
    .map((r) => {
      const p = problems(cap.get(r.key))
      return `<tr><td><a href="#${r.key}">${esc(r.title)}</a></td><td class="num">${r.same}</td><td class="num">${r.differ}</td><td class="num">${r.unknown}</td><td class="num">${p === undefined ? '-' : p}</td></tr>`
    })
    .join('')
  const sections = code
    .map((r) => {
      const pairs = r.pairs
        .map((p) => {
          if (p.error) return `<h4>${esc(p.name)}</h4><p class="err">${esc(p.error)}</p>`
          const rows = p.rows
            .map((row) => `<tr class="${row.verdict}"><td>${row.key}</td><td>${esc(row.fo)}</td><td>${esc(row.pb)}</td><td>${esc(verdictOf(row))}</td></tr>`)
            .join('')
          return `<h4>${esc(p.name)}</h4><p class="src">fo-mobile <code>${esc(p.fo)}</code> · push-bot <code>${esc(p.pb)}</code></p><table><tr><th>속성</th><th>fo-mobile</th><th>push-bot</th><th>판정</th></tr>${rows}</table>`
        })
        .join('')
      const c = cap.get(r.key)
      const shots = c
        ? `<div class="shots">${c.shots
            .map(
              (s) =>
                `<figure><figcaption>${s.app === 'fo' ? 'fo-mobile' : 'push-bot'} · ${s.mode === 'light' ? '라이트' : '다크'}</figcaption>${
                  s.image && !s.error
                    ? `<a href="${esc(s.image.split('/').pop() as string)}"><img src="${esc(s.image.split('/').pop() as string)}" width="180" loading="lazy" alt=""></a>`
                    : ''
                }<ul>${s.error ? `<li class="err">${esc(s.error)}</li>` : ''}${s.findings.map((f) => `<li>${KIND[f.kind]}: ${esc(f.detail)}</li>`).join('') || (s.error ? '' : '<li class="ok">문제 없음</li>')}</ul></figure>`,
            )
            .join('')}</div>`
        : '<p class="src">캡처 안 함</p>'
      return `<section id="${r.key}"><h2>${esc(r.title)} <small>${counts(r)}</small></h2><h3>보이는지 (캡처)</h3>${shots}<h3>값 (코드)</h3>${pairs}</section>`
    })
    .join('')
  return `<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>push-bot 디자인 일치</title><style>
:root{--bg:#fff;--fg:#16191d;--mute:#646b75;--line:#ebedf0;--diff:#fdecec;--only:#fff6e0;--same:#fff}
@media (prefers-color-scheme:dark){:root{--bg:#0f1012;--fg:#f3f4f6;--mute:#8c939c;--line:#2a2d33;--diff:#3a1d1f;--only:#3a321c;--same:#0f1012}}
body{background:var(--bg);color:var(--fg);font:14px/1.5 -apple-system,system-ui,sans-serif;margin:0 auto;padding:16px;max-width:1100px}
table{border-collapse:collapse;width:100%;margin:4px 0 12px}td,th{border-bottom:1px solid var(--line);padding:4px 8px;text-align:left;vertical-align:top}
.num{text-align:right;font-variant-numeric:tabular-nums}tr.diff{background:var(--diff)}tr.fo-only,tr.pb-only{background:var(--only)}tr.unknown td{color:var(--mute)}
.src,small{color:var(--mute)}.err{color:#d33}.ok{color:var(--mute)}code{font-size:12px}
.shots{display:flex;flex-wrap:wrap;gap:12px}figure{margin:0;width:180px}figcaption{font-weight:600}figure ul{padding-left:16px;margin:4px 0}
img{border:1px solid var(--line);border-radius:8px;max-width:100%;height:auto}section{border-top:2px solid var(--line);margin-top:24px}
</style></head><body><h1>push-bot 디자인 일치</h1>
<p class="src">fo-mobile <code>${meta.foCommit}</code> · push-bot <code>${meta.pbCommit}</code> · ${esc(meta.when)}${meta.device ? ` · ${esc(meta.device)}` : ''}</p>
<p>값은 코드로만 판정해요. ${NOTE} 캡처는 요소가 보이는지만 봐요: 기대한 요소가 있는지, 화면 안에 있는지, 다른 요소와 겹치지 않는지. 다크에서 잘 읽히는지는 스크린샷을 눈으로 봐요.</p>
<table><tr><th>화면</th><th class="num">일치</th><th class="num">불일치</th><th class="num">판정 불가</th><th class="num">캡처 문제</th></tr>${summary}</table>${sections}</body></html>`
}

export const markdown = (code: CodeResult[], capture: CaptureResult[]) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const lines = ['| 화면 | 일치 | 불일치 | 판정 불가 | 캡처 문제 |', '|---|---|---|---|---|']
  for (const r of code) {
    const c = cap.get(r.key)
    const found =
      c?.shots.flatMap((s) => [...(s.error ? [`${s.app}/${s.mode} 실패`] : []), ...s.findings.map((f) => `${s.app}/${s.mode} ${KIND[f.kind]}: ${f.detail}`)]) ??
      []
    lines.push(`| ${r.title} | ${r.same} | ${r.differ} | ${r.unknown} | ${c ? found.join('<br>') || '없음' : '-'} |`)
  }
  lines.push('', NOTE, '', '| 화면 | 요소 | 속성 | fo-mobile | push-bot | 판정 |', '|---|---|---|---|---|---|')
  const cell = (s: string) => s.replace(/\|/g, '/')
  for (const r of code)
    for (const p of r.pairs) {
      if (p.error) lines.push(`| ${r.title} | ${p.name} | - | - | - | ${cell(p.error)} |`)
      for (const row of p.rows.filter((x) => x.verdict !== 'same'))
        lines.push(
          `| ${r.title} | ${p.name} | ${row.key} | ${cell(row.fo)} | ${cell(row.pb)} | ${VERDICT[row.verdict]}${row.why ? `: ${cell(row.why)}` : ''} |`,
        )
    }
  return `${lines.join('\n')}\n`
}

// One stacked bar per screen: matched, different and unjudged value rows, on one scale for every screen.
export const svg = (code: CodeResult[], capture: CaptureResult[]) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const rowH = 22
  const most = Math.max(1, ...code.map((r) => r.same + r.differ + r.unknown))
  const w = (n: number) => (n / most) * 200
  const h = 64 + code.length * rowH
  const bars = code
    .map((r, i) => {
      const y = 32 + i * rowH
      const p = problems(cap.get(r.key))
      const parts = [
        [r.same, '#5B4CF0'],
        [r.differ, '#E5484D'],
        [r.unknown, 'url(#unk)'],
      ] as const
      let x = 110
      const rects = parts
        .map(([n, fill]) => {
          const rect = n ? `<rect x="${x}" y="${y + 3}" width="${w(n)}" height="14" fill="${fill}"/>` : ''
          x += w(n)
          return rect
        })
        .join('')
      return `<text x="8" y="${y + 14}">${esc(r.title)}</text>${rects}<text x="318" y="${y + 14}">${r.same} · ${r.differ} · ${r.unknown}</text><text x="430" y="${y + 14}">${p === undefined ? '캡처 안 함' : p === 0 ? '문제 없음' : `${p}건`}</text>`
    })
    .join('')
  const foot = 40 + code.length * rowH
  return `<svg xmlns="http://www.w3.org/2000/svg" width="560" height="${h}" font-family="-apple-system,system-ui,sans-serif" font-size="12" fill="#16191D"><defs><pattern id="unk" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="#E9EBEE"/><rect width="2" height="6" fill="#9AA0A8"/></pattern></defs><rect width="100%" height="100%" fill="#fff"/><text x="8" y="18" font-weight="700">화면</text><text x="110" y="18" font-weight="700">값 행: <tspan fill="#5B4CF0">일치</tspan> · <tspan fill="#E5484D">불일치</tspan> · 판정 불가(빗금)</text><text x="430" y="18" font-weight="700">캡처 문제</text>${bars}<text x="8" y="${foot + 4}" font-size="11" fill="#646B75">요소 × 속성 행 수. 기본값과 맞춘 행 포함, 짝을 지은 요소만 셌어요. 화면 일치율이 아니에요.</text></svg>\n`
}
