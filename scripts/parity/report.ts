// Turns the code and capture results into one HTML page per run, a Markdown digest, and a small SVG for the repo.
import type { CaptureResult } from './capture'
import type { CodeResult } from './code'

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const pct = (r: CodeResult) => (r.compared ? Math.round((r.same / r.compared) * 100) : 0)

const VERDICT: Record<string, string> = { same: '같음', diff: '다름', 'fo-only': 'fo에만', 'pb-only': 'push-bot에만', unknown: '코드로 못 읽음' }
const KIND: Record<string, string> = { missing: '없음', offscreen: '화면 밖', overlap: '겹침', blank: '거의 빈 화면' }

export type Meta = { foCommit: string; pbCommit: string; when: string; device?: string }

const problems = (c: CaptureResult | undefined) => (c ? c.shots.reduce((n, s) => n + s.findings.length + (s.error ? 1 : 0), 0) : undefined)

export const html = (code: CodeResult[], capture: CaptureResult[], meta: Meta) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const summary = code
    .map((r) => {
      const p = problems(cap.get(r.key))
      return `<tr><td><a href="#${r.key}">${esc(r.title)}</a></td><td class="num">${pct(r)}%</td><td class="num">${r.same} / ${r.compared}</td><td class="num">${p === undefined ? '-' : p}</td></tr>`
    })
    .join('')
  const sections = code
    .map((r) => {
      const pairs = r.pairs
        .map((p) => {
          if (p.error) return `<h4>${esc(p.name)}</h4><p class="err">${esc(p.error)}</p>`
          const rows = p.rows
            .map((row) => `<tr class="${row.verdict}"><td>${row.key}</td><td>${esc(row.fo)}</td><td>${esc(row.pb)}</td><td>${VERDICT[row.verdict]}</td></tr>`)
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
      return `<section id="${r.key}"><h2>${esc(r.title)} <small>코드 ${pct(r)}% (${r.same}/${r.compared})</small></h2><h3>보이는지 (캡처)</h3>${shots}<h3>값 (코드)</h3>${pairs}</section>`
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
<p>값은 코드로만 판정해요(같음/비교한 속성 수). 캡처는 요소가 보이는지만 봐요: 기대한 요소가 있는지, 화면 안에 있는지, 다른 요소와 겹치지 않는지. 다크에서 잘 읽히는지는 스크린샷을 눈으로 봐요.</p>
<table><tr><th>화면</th><th class="num">코드 일치</th><th class="num">같음 / 비교</th><th class="num">캡처 문제</th></tr>${summary}</table>${sections}</body></html>`
}

export const markdown = (code: CodeResult[], capture: CaptureResult[]) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const lines = ['| 화면 | 코드 일치 | 캡처 문제 |', '|---|---|---|']
  for (const r of code) {
    const c = cap.get(r.key)
    const found =
      c?.shots.flatMap((s) => [...(s.error ? [`${s.app}/${s.mode} 실패`] : []), ...s.findings.map((f) => `${s.app}/${s.mode} ${KIND[f.kind]}: ${f.detail}`)]) ??
      []
    lines.push(`| ${r.title} | ${pct(r)}% (${r.same}/${r.compared}) | ${c ? found.join('<br>') || '없음' : '-'} |`)
  }
  lines.push('', '| 화면 | 요소 | 속성 | fo-mobile | push-bot | 판정 |', '|---|---|---|---|---|---|')
  for (const r of code)
    for (const p of r.pairs)
      for (const row of p.rows.filter((x) => x.verdict !== 'same' && x.verdict !== 'unknown'))
        lines.push(`| ${r.title} | ${p.name} | ${row.key} | ${row.fo.replace(/\|/g, '/')} | ${row.pb.replace(/\|/g, '/')} | ${VERDICT[row.verdict]} |`)
  return `${lines.join('\n')}\n`
}

// One bar per screen: the share of compared values that match, and the capture problems found.
export const svg = (code: CodeResult[], capture: CaptureResult[]) => {
  const cap = new Map(capture.map((c) => [c.key, c]))
  const rowH = 22
  const h = 40 + code.length * rowH
  const bars = code
    .map((r, i) => {
      const y = 32 + i * rowH
      const p = problems(cap.get(r.key))
      return `<text x="8" y="${y + 14}">${esc(r.title)}</text><rect x="120" y="${y + 3}" width="200" height="14" rx="3" fill="#E9EBEE"/><rect x="120" y="${y + 3}" width="${pct(r) * 2}" height="14" rx="3" fill="#5B4CF0"/><text x="328" y="${y + 14}">${pct(r)}% (${r.same}/${r.compared})</text><text x="440" y="${y + 14}">${p === undefined ? '-' : p === 0 ? '문제 없음' : `${p}건`}</text>`
    })
    .join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" width="540" height="${h}" font-family="-apple-system,system-ui,sans-serif" font-size="12" fill="#16191D"><rect width="100%" height="100%" fill="#fff"/><text x="8" y="18" font-weight="700">화면</text><text x="120" y="18" font-weight="700">코드 값 일치</text><text x="440" y="18" font-weight="700">캡처 문제</text>${bars}</svg>\n`
}
