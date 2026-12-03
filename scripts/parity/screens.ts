// biome-ignore-all lint/suspicious/noTemplateCurlyInString: the finds are Contract source text, not JS templates.
// Which fo-mobile element each push-bot element copies, screen by screen, and what each screen must show on the simulator.
// A pair names the fo-mobile file and StyleSheet key (or JSX tag) and the push-bot Contract file and a text on its view line.
import { paletteOf } from '../../domain/bots/palette'
import { type Unjudged, VIEWPORT_WIDTH } from './compare'
import type { FoTarget } from './fo'
import type { PbTarget } from './pb'

// `light`: the push-bot element sits under color-scheme="light" (fo-mobile paints it with fixed light colors).
// `unjudged`: keys the reader cannot judge from code, each with the two values as judged and why they match. They count as
// unjudged unless the reader finds them the same; a value that moves from the one judged is a difference again.
export type Pair = { name: string; fo: FoTarget; pb: PbTarget; props?: string[]; light?: boolean; unjudged?: Record<string, Unjudged> }

// How to reach a screen from a fresh launch: tap the element whose label is, starts with or contains the text, in order
// (`@x,y` a point, `~up` a scroll). The plan row's label is its value: fo-mobile's mock is PRO, the local account FREE.
export type Steps = string[]

export type Screen = {
  key: string
  title: string
  pairs: Pair[]
  // Labels that must be on screen, visible and not covered, in both apps (they share these words).
  expect?: string[]
  fo?: Steps
  pb?: Steps
}

const BOTS = 'src/features/bots/components'
const CHAT = 'src/features/chat/components'
const MAT = 'src/features/materials/components'
const SHARED = 'src/shared/components'
// fo-mobile's Bot tab opens the Push Bot chat, and in mock mode asks for consent on every launch in a sheet AXe cannot
// see: tap its button by point. The point is iPhone 17 Pro's; run.ts refuses another device unless FO_CONSENT_POINT
// (`x,y` in points) is set. Its Bot home is one step back. push-bot opens on its Bot home.
export const CONSENT_DEVICE = 'iPhone-17-Pro'
const FO_HOME = ['Bot', `@${process.env.FO_CONSENT_POINT ?? '201,816'}`, 'Bot 홈']
const FO_ACCOUNT = [...FO_HOME, '계정']
const SHELL = { file: 'src/features/my/components/settings-shell.tsx', style: 'content' }
// The phone the pairs are read on: a hook's window size, and one Bot color for the swatches and dots.
const WINDOW = { useWindowDimensions: { width: VIEWPORT_WIDTH } }
const TEAL = paletteOf('teal').body
const HOME_CHROME = { chrome: 'src/features/bots/constants.ts#HOME_CHROME.regular', c: 'src/features/bots/constants.ts#HOME_CHROME.regular' }

export const SCREENS: Screen[] = [
  {
    key: 'bot-home',
    title: 'Bot 홈',
    expect: ['새 회사 Bot 만들기', 'Push Bot 대화 열기', '모아페이 Bot', '소담헬스 Bot', '검색'],
    fo: FO_HOME,
    pb: [],
    pairs: [
      {
        name: '행 상자',
        fo: { file: `${BOTS}/home/bot-home-row.tsx`, style: 'box', scope: HOME_CHROME },
        pb: { file: 'screens/bots/home.contract', find: 'link appearance="none" color="push.t1" text-align="left" href=path("chat", row.id)' },
      },
      {
        name: '행 마스코트',
        fo: { file: `${BOTS}/home/bot-home-row.tsx`, tag: 'Mascot', scope: HOME_CHROME, props: ['size'] },
        pb: { file: 'screens/bots/home.contract', find: 'Mascot(size=52' },
        props: ['size'],
      },
      {
        name: '행 이름',
        fo: { file: `${BOTS}/home/bot-home-row.tsx`, style: 'name', scope: HOME_CHROME },
        pb: { file: 'screens/bots/home.contract', find: 'text row.name' },
      },
      {
        name: '행 시간',
        fo: { file: `${BOTS}/home/bot-home-row.tsx`, style: 'time', scope: HOME_CHROME },
        pb: { file: 'screens/bots/home.contract', find: 'text row.time' },
      },
      {
        name: '행 마지막 줄',
        fo: { file: `${BOTS}/home/bot-home-row.tsx`, style: 'line', scope: HOME_CHROME },
        pb: { file: 'screens/bots/home.contract', find: 'text row.line' },
      },
      {
        name: '구역 제목',
        fo: { file: `${BOTS}/home/bot-home-section-title.tsx`, style: 'sect', scope: HOME_CHROME },
        pb: { file: 'screens/bots/home.contract', find: 'text found.botTitle' },
      },
    ],
  },
  {
    key: 'new-bot',
    title: '새 Bot',
    expect: ['Bot 만들기', '이름', '회사, 공고, 링크로 찾아보세요', '만들기'],
    fo: [...FO_HOME, '새 회사 Bot 만들기'],
    pb: ['새 회사 Bot 만들기'],
    pairs: [
      {
        name: '머리 제목',
        fo: { file: `${BOTS}/new/bot-new-header.tsx`, style: 'title' },
        pb: { file: 'screens/bots/new-bot.contract', find: 'testId="new-title"' },
      },
      {
        name: '미리보기 마스코트',
        fo: { file: `${BOTS}/new/bot-preview.tsx`, tag: 'Mascot', props: ['size'] },
        pb: { file: 'screens/bots/new-bot.contract', find: 'Mascot(size=120' },
        props: ['size'],
      },
      {
        name: '미리보기 이름',
        // A posting picked: the company name, 800 and t1. WordClampText's wrapper sets the width.
        fo: { file: `${BOTS}/new/bot-preview.tsx`, style: ['previewName', 'previewNameWrap'], args: { name: '모아페이' } },
        pb: { file: 'screens/bots/new-bot.contract', find: 'testId="preview-name"', when: { picked: true } },
      },
      {
        name: '미리보기 부제',
        fo: { file: `${BOTS}/new/bot-preview.tsx`, style: 'previewSub' },
        pb: { file: 'screens/bots/new-bot.contract', find: 'testId="preview-sub"' },
      },
      {
        name: '색 견본 줄',
        fo: { file: `${BOTS}/new/color-swatches.tsx`, style: 'swatches', outer: { file: `${BOTS}/new/bot-new-form.tsx`, style: 'swatchWrap' } },
        pb: { file: 'screens/bots/new-bot.contract', find: 'testId="swatches"' },
      },
      {
        name: '색 견본 칸',
        fo: { file: `${BOTS}/new/color-swatch.tsx`, style: 'swatch' },
        pb: { file: 'screens/bots/new-bot.contract', find: 'testId=`swatch-${s.name}`' },
      },
      {
        name: '색 견본 점',
        fo: { file: `${BOTS}/new/color-swatch.tsx`, style: 'dot', args: { name: 'teal' } },
        pb: { file: 'screens/bots/new-bot.contract', find: 'column width=34 height=34 border-radius=17', data: { 's.body': TEAL } },
      },
    ],
  },
  {
    key: 'bot-profile',
    title: 'Bot 프로필',
    expect: ['모아페이', '색', '알림', '삭제'],
    fo: [...FO_HOME, '모아페이 Bot', '모아페이 Bot 프로필 보기'],
    pb: ['모아페이 Bot', '더 보기', '프로필 보기'],
    pairs: [
      {
        name: '머리 묶음',
        fo: { file: `${BOTS}/profile/bot-profile-head.tsx`, style: 'head' },
        pb: { file: 'screens/bots/profile.contract', find: 'column align-items="center" gap=4 padding="4px 28px 20px"' },
      },
      {
        name: '이름',
        fo: { file: `${BOTS}/profile/bot-profile-head.tsx`, style: 'name', scope: { size: 'src/features/bots/constants.ts#PROFILE_HEAD.regular' } },
        pb: { file: 'screens/bots/profile.contract', find: 'testId="profile-name"' },
      },
      {
        name: '부제',
        fo: { file: `${BOTS}/profile/bot-profile-head.tsx`, style: 'sub', scope: { size: 'src/features/bots/constants.ts#PROFILE_HEAD.regular' } },
        pb: { file: 'screens/bots/profile.contract', find: 'testId="profile-sub"' },
        unjudged: {
          maxWidth: {
            fo: '없음',
            pb: '100%',
            why: "fo-mobile's one-line Text (numberOfLines 1) stops at its parent's width; a nowrap CSS text needs max-width 100% to do the same",
          },
        },
      },
      {
        name: '묶음 카드',
        // The first group: BotProfileView's group wrapper holds it 20 from the sides.
        fo: { file: `${SHARED}/settings-group.tsx`, style: 'card', outer: { file: `${BOTS}/profile/bot-profile-view.tsx`, style: 'group' } },
        pb: { file: 'screens/bots/profile.contract', find: 'column margin=(i > 0 ? "12px 20px 0" : "0 20px")', when: { 'i > 0': false } },
      },
      {
        name: '색 줄',
        fo: { file: `${BOTS}/profile/bot-profile-row.tsx`, style: 'colorRow' },
        pb: { file: 'screens/bots/profile.contract', find: 'testId="row-color"' },
      },
      {
        name: '색 줄 이름',
        fo: { file: `${BOTS}/profile/bot-profile-row.tsx`, style: ['colorLabel', 'colorLabelLine'] },
        pb: { file: 'screens/bots/profile.contract', find: 'text r.label class=b1 line-height="1.375rem" flex=1', nth: 2 },
      },
      {
        name: '색 점',
        fo: { file: `${BOTS}/profile/bot-profile-row.tsx`, style: 'colorDot', args: { bot: { color: 'teal' } } },
        pb: { file: 'screens/bots/profile.contract', find: 'column width=22 height=22 border-radius=11', data: { 'p.body': TEAL } },
      },
    ],
  },
  {
    key: 'bot-color',
    title: '색 시트',
    expect: ['Bot 색', '적용'],
    fo: [...FO_HOME, '모아페이 Bot', '모아페이 Bot 프로필 보기', '색'],
    pb: ['모아페이 Bot', '더 보기', '프로필 보기', '색'],
    pairs: [
      {
        name: '제목',
        fo: { file: `${BOTS}/profile/bot-color-sheet.tsx`, style: 'title' },
        pb: { file: 'screens/bots/sheets.contract', find: 'testId="color-title"' },
      },
      {
        name: '견본 점',
        fo: { file: `${BOTS}/profile/color-row.tsx`, style: 'dot', args: { color: 'teal' } },
        pb: { file: 'screens/bots/sheets.contract', find: 'column width=28 height=28 border-radius=14', data: { 'swatch.body': TEAL } },
      },
      // fo-mobile draws a swatch as a 28 dot inside a ring of padding 3 and border 2 when picked, padding 5 and no border
      // when not; push-bot keeps the 2 border and paints it transparent, so both rings are 38 across.
      {
        name: '견본 고리 (고른 색)',
        fo: { file: `${BOTS}/profile/color-row.tsx`, style: ['ring', 'ringOn'] },
        pb: { file: 'screens/bots/sheets.contract', find: 'column padding=3 border-radius=999 border-width=2', when: { on: true } },
      },
    ],
  },
  {
    key: 'chat',
    title: '채팅',
    expect: ['모아페이', '더 보기', '첨부', '보내기'],
    fo: [...FO_HOME, '모아페이 Bot'],
    pb: ['모아페이 Bot'],
    pairs: [
      {
        name: '내 말풍선',
        // One line: no minWidth. A wrapped message gets minWidth = maxWidth in fo-mobile, which a CSS box does by itself.
        fo: {
          file: `${CHAT}/bubbles.tsx`,
          style: 'bubble',
          args: { minWidth: undefined },
          outer: { file: `${CHAT}/entries/user.tsx`, style: 'bubble', args: WINDOW },
        },
        pb: { file: 'screens/chat/bubbles.contract', find: 'testId=`user-${row.id}`' },
        unjudged: {
          maxWidth: {
            fo: '326.84',
            pb: 'calc(82% + 30px)',
            why: 'fo-mobile userBubbleMax: (window - 40) × 0.82 + 30; push-bot 82% of the transcript, padded 20 a side, + 30 (screens/chat/attach.test.contract checks it on a 393 screen)',
          },
        },
      },
      {
        name: 'Bot 말풍선',
        fo: { file: `${CHAT}/entries/bubble.tsx`, style: 'bubble', args: { ...WINDOW, gap: 6 } },
        pb: { file: 'screens/chat/bubbles.contract', find: 'testId=`bot-${row.id}`' },
        unjudged: {
          gap: {
            fo: '6',
            pb: '0',
            why: 'fo-mobile 6 (BUBBLE_LAYOUT.defaultGap) sits on the bubble; push-bot puts gap=6 on the column inside it (Exact fill-covers-late-children)',
          },
          maxWidth: {
            fo: '318.56',
            pb: '88%',
            why: 'fo-mobile botBubbleMax: (window - 40) × 0.88; push-bot 88% of the transcript, padded 20 a side (screens/chat/attach.test.contract checks it on a 393 screen)',
          },
        },
      },
      {
        name: '입력창 글자',
        // Empty field at text size 1: ComposerBody passes type.h3.lineHeight (24).
        fo: { file: `${CHAT}/composer/composer-field.tsx`, style: 'input', args: { fontScale: 1, lineHeight: 24, input: { value: '' } } },
        pb: { file: 'screens/chat/chat.contract', find: 'textarea id="composer"' },
        unjudged: {
          paddingTop: {
            fo: '0',
            pb: '10',
            why: 'one line, not the box layout: fo-mobile centers the 24 line in its 44 field row (fieldRow minHeight 44, justifyContent center), 10 above and below, as push-bot pads it',
          },
          paddingBottom: {
            fo: '0',
            pb: '10',
            why: 'one line, not the box layout: fo-mobile centers the 24 line in its 44 field row, 10 below, as push-bot pads it',
          },
          paddingLeft: {
            fo: '0',
            pb: '4',
            why: "with the tools shown (showTools, the default): fo-mobile's field row pads 4 a side (fieldRowTools), push-bot pads the textarea 4",
          },
          paddingRight: {
            fo: '0',
            pb: '4',
            why: "with the tools shown (showTools, the default): fo-mobile's field row pads 4 a side (fieldRowTools), push-bot pads the textarea 4",
          },
          height: {
            fo: '24',
            pb: '없음',
            why: 'push-bot sizes the textarea to its content (rows=1, field-sizing content): one 24 line when empty, as fo-mobile sets',
          },
        },
      },
      {
        name: '입력창 알약',
        fo: { file: `${CHAT}/composer-body.tsx`, style: 'pill' },
        pb: { file: 'screens/chat/chat.contract', find: 'testId="composer-pill"' },
      },
    ],
  },
  {
    key: 'materials',
    title: '자료함',
    expect: ['서류', '링크', '김서준_백엔드_이력서'],
    fo: [...FO_HOME, '자료'],
    pb: ['자료함'],
    pairs: [
      {
        name: '자료 줄',
        fo: { file: `${MAT}/material-item.tsx`, style: 'row', variants: { large: 'false' } },
        pb: { file: 'components/materials-list.contract', find: 'row align-items="center" gap=12 min-height=68' },
      },
      {
        name: '자료 이름',
        fo: { file: `${MAT}/material-item.tsx`, style: 'title' },
        pb: { file: 'components/materials-list.contract', find: 'text r.title class=b1 font-weight=600' },
      },
      {
        name: '보내기 버튼',
        fo: { file: `${MAT}/material-item.tsx`, style: 'send', variants: { large: 'false' } },
        pb: { file: 'components/materials-list.contract', find: 'testId=`send-${r.kind}-${r.id}`' },
      },
    ],
  },
  {
    key: 'material-detail',
    title: '자료 상세',
    pairs: [
      {
        name: '정보 카드',
        fo: { file: `${MAT}/material-facts.tsx`, style: 'card' },
        pb: { file: 'screens/materials/material-sheet.contract', find: 'testId="material-facts"' },
        unjudged: {
          columnGap: {
            fo: '8',
            pb: '12',
            why: "fo-mobile's 12 between a label and its value is each row's gap (styles.row); push-bot's grid puts it between its two columns",
          },
        },
      },
      {
        name: '정보 이름',
        fo: { file: `${MAT}/material-facts.tsx`, style: 'label', args: { labelWidth: 0 } },
        pb: { file: 'screens/materials/material-sheet.contract', find: 'text f.label' },
      },
      {
        name: '정보 값',
        fo: { file: `${MAT}/material-facts.tsx`, style: 'value' },
        pb: { file: 'screens/materials/material-sheet.contract', find: 'text keepWords(f.value)' },
      },
    ],
  },
  {
    key: 'account',
    title: '계정 (나)',
    expect: ['이번 달 사용량', 'Bot이 참고하는 내 정보', '말투', '실행 방식', '기억'],
    fo: FO_ACCOUNT,
    pb: ['나'],
    pairs: [
      {
        name: '프로필 묶음',
        fo: { file: `${CHAT}/account/account-page.tsx`, style: 'profile' },
        pb: { file: 'screens/me/home.contract', find: 'column align-items="center" gap=8 padding="8px 20px 4px 20px"' },
      },
      { name: '이름', fo: { file: `${CHAT}/account/account-page.tsx`, style: 'name' }, pb: { file: 'screens/me/home.contract', find: 'testId="me-name"' } },
      {
        name: '줄',
        fo: { file: `${CHAT}/account/account-row.tsx`, style: 'row' },
        pb: { file: 'screens/me/parts.contract', find: 'link href=href testId=testId' },
      },
      {
        name: '줄 이름',
        fo: { file: `${CHAT}/account/account-row.tsx`, style: 'label', args: { bold: false } },
        pb: { file: 'screens/me/parts.contract', find: 'text label flex=1 class=b1 font-weight=(bold', when: { bold: false } },
      },
    ],
  },
  {
    key: 'settings',
    title: '설정 묶음',
    expect: ['설정'],
    // fo-mobile's settings are the Push app's (마이 > 설정); its Bot account sheet has none.
    fo: ['마이', '설정'],
    pb: ['나', '~up', '설정'],
    pairs: [
      {
        name: '묶음 제목',
        // SettingsShell pads its groups 20 a side and sets them 22 apart; push-bot puts both on the title.
        fo: { file: `${SHARED}/settings-group.tsx`, style: 'title', inset: { parent: SHELL, into: 'padding', gapAbove: true } },
        pb: { file: 'screens/me/parts.contract', find: 'text label color="push.t3" font-weight=700' },
      },
      {
        name: '묶음 카드',
        fo: { file: `${SHARED}/settings-group.tsx`, style: 'card', inset: { parent: SHELL, into: 'margin' } },
        pb: { file: 'screens/me/parts.contract', find: 'column margin="0 20px" padding="0 16px"' },
      },
      {
        name: '묶음 설명',
        fo: { file: `${SHARED}/settings-group.tsx`, style: 'note', inset: { parent: SHELL, into: 'padding' } },
        pb: { file: 'screens/me/parts.contract', find: 'text text color="push.t3"' },
      },
      {
        name: '줄',
        fo: { file: `${SHARED}/settings-row.tsx`, style: 'row' },
        pb: {
          file: 'screens/me/settings.contract',
          find: 'row display="flex" align-items="center" gap=12 min-height=56 padding="8px 0" box-sizing="border-box"',
        },
      },
      {
        name: '화면 머리 제목',
        fo: { file: `${CHAT}/page-modal/page-modal-header.tsx`, style: 'title' },
        pb: { file: 'screens/me/parts.contract', find: 'text title role="heading" aria-level=2' },
      },
    ],
  },
  {
    key: 'usage',
    title: '사용량',
    expect: ['사용량', '크레딧 구매'],
    fo: [...FO_ACCOUNT, '이번 달 사용량'],
    pb: ['나', '이번 달 사용량'],
    pairs: [
      {
        name: '카드',
        fo: { file: `${CHAT}/usage-page.tsx`, style: 'card' },
        pb: { file: 'screens/me/billing.contract', find: 'column margin="16px 20px 0 20px" padding="18px 16px"' },
      },
      { name: '퍼센트', fo: { file: `${CHAT}/usage-page.tsx`, style: 'percent' }, pb: { file: 'screens/me/billing.contract', find: 'testId="usage-percent"' } },
      { name: 'Bot별 이름', fo: { file: `${CHAT}/usage-page.tsx`, style: 'name' }, pb: { file: 'screens/me/billing.contract', find: 'text b.name' } },
      { name: 'Bot별 숫자', fo: { file: `${CHAT}/usage-page.tsx`, style: 'nums' }, pb: { file: 'screens/me/billing.contract', find: 'text b.percent' } },
    ],
  },
  {
    key: 'plan',
    title: '플랜',
    expect: ['플랜', 'FREE', 'PRO', 'ULTRA'],
    fo: [...FO_ACCOUNT, 'PRO'],
    pb: ['나', 'FREE'],
    pairs: [
      {
        name: '플랜 카드',
        fo: { file: `${CHAT}/plan/plan-card.tsx`, style: 'card' },
        pb: { file: 'screens/me/billing.contract', find: 'testId=`plan-card-${p.key}`', when: { 'p.current': false } },
      },
      {
        name: '플랜 카드 (지금 플랜)',
        fo: { file: `${CHAT}/plan/plan-card.tsx`, style: ['card', 'cardOn'] },
        pb: { file: 'screens/me/billing.contract', find: 'testId=`plan-card-${p.key}`', when: { 'p.current': true } },
      },
      { name: '가격', fo: { file: `${CHAT}/plan/plan-card.tsx`, style: 'price' }, pb: { file: 'screens/me/billing.contract', find: 'text p.price' } },
    ],
  },
  {
    key: 'memories',
    title: '기억',
    expect: ['기억', '주 2일 이상 재택근무를 원해요.'],
    fo: [...FO_ACCOUNT, '~up', '기억'],
    pb: ['나', '~up', '기억'],
    pairs: [
      {
        name: '기억 줄',
        fo: { file: `${CHAT}/memories/memory-row.tsx`, style: 'row' },
        pb: { file: 'screens/me/memories.contract', find: 'testId=`memory-${i}`' },
      },
    ],
  },
  // Login, terms and the document viewer are compared in code only: capturing them needs a signed-out app (login, terms)
  // or a document body the local push-be does not have (viewer).
  {
    key: 'login',
    title: '로그인',
    pairs: [
      {
        name: '제목',
        fo: { file: 'src/screens/auth/sign-in-screen.tsx', style: 'title' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="title-signed-out"' },
      },
      {
        name: '로고 위 묶음',
        // A regular phone (compact is under 700 high). insets.top 0 assumes push-bot's page sits below the safe area already;
        // screens/auth/auth.test.contract measures the hero 132 from the page's top on the web, iOS confirms the rest.
        fo: { file: 'src/screens/auth/sign-in-screen.tsx', style: 'hero', args: { insets: { top: 0 }, compact: false } },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="signed-out-hero"', when: { compact: false } },
      },
      {
        name: '로고 위 묶음 (작은 폰)',
        // A window under COMPACT_HEIGHT 700 (iPhone SE).
        fo: { file: 'src/screens/auth/sign-in-screen.tsx', style: 'hero', args: { insets: { top: 0 }, compact: true } },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="signed-out-hero"', when: { compact: true } },
      },
      {
        name: '로고',
        fo: { file: 'src/screens/auth/sign-in-screen.tsx', style: 'logo' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="mascot-logo"' },
      },
      {
        name: '휴대폰 번호 제목',
        fo: { file: 'src/screens/auth/phone-screen.tsx', style: 'title' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="title-phone"' },
      },
      {
        name: '휴대폰 번호 설명',
        fo: { file: 'src/screens/auth/phone-screen.tsx', style: 'subtitle' },
        pb: { file: 'screens/auth/gate.contract', find: 'text keepWords("지원 결과와 면접 일정을' },
      },
      {
        name: '휴대폰 본문',
        fo: { file: 'src/screens/auth/phone-screen.tsx', style: 'body' },
        pb: { file: 'screens/auth/gate.contract', find: 'column flex=1 min-height=0 padding="12px 24px 0"', nth: 2 },
      },
      {
        name: '번호 입력 줄',
        fo: { file: 'src/features/auth/components/phone-field.tsx', style: 'row', outer: { file: 'src/screens/auth/phone-screen.tsx', style: 'field' } },
        pb: { file: 'screens/auth/gate.contract', find: 'row gap=8 margin-top=28' },
      },
      {
        name: '국가번호 칸',
        fo: { file: 'src/features/auth/components/phone-field.tsx', style: 'country' },
        pb: { file: 'screens/auth/gate.contract', find: 'aria-label="국가번호 +82"' },
      },
      {
        name: '번호 칸',
        fo: { file: 'src/features/auth/components/phone-field.tsx', style: 'field' },
        pb: {
          file: 'screens/auth/gate.contract',
          find: 'row flex=1 min-width=0 height=56 box-sizing="border-box" padding="0 14px"',
          when: { phoneFocused: false },
        },
      },
      {
        name: '오류 문구',
        fo: { file: 'src/screens/auth/phone-screen.tsx', style: 'error' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="phone-error"' },
      },
    ],
  },
  {
    key: 'terms',
    title: '약관 동의',
    pairs: [
      {
        name: '전체 동의 줄',
        fo: {
          file: 'src/features/auth/components/terms-all-row.tsx',
          style: 'row',
          outer: { file: 'src/features/auth/components/terms-consent-form.tsx', style: 'all' },
        },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="terms-all"' },
      },
      {
        name: '항목 누름 영역',
        fo: { file: 'src/features/auth/components/term-row.tsx', style: 'check' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="term-service"' },
      },
      {
        name: '항목 글자 묶음',
        fo: { file: 'src/features/auth/components/term-row.tsx', style: 'labels' },
        pb: { file: 'screens/auth/gate.contract', find: 'row flex=1 min-height=24 align-items="center" gap=8', nth: 2 },
      },
      {
        name: '필수 배지',
        fo: { file: 'src/features/auth/components/term-row.tsx', style: 'badge', args: { required: true } },
        pb: { file: 'screens/auth/gate.contract', find: 'text "필수" class=c1', nth: 2 },
      },
      {
        name: '항목 이름',
        fo: { file: 'src/features/auth/components/term-row.tsx', style: 'label' },
        pb: { file: 'screens/auth/gate.contract', find: 'text "서비스 이용약관" class=b2' },
      },
      {
        name: '자세히 보기',
        fo: { file: 'src/features/auth/components/term-row.tsx', style: 'chevron' },
        pb: { file: 'screens/auth/gate.contract', find: 'testId="open-service"' },
      },
    ],
  },
  {
    key: 'terms-doc',
    title: '약관 문서',
    pairs: [
      {
        name: '문서 제목',
        fo: { file: 'src/features/auth/components/legal-document.tsx', style: 'title' },
        pb: { file: 'components/terms/terms.contract', find: 'testId="terms-title"' },
      },
      {
        name: '본문 줄',
        fo: { file: 'src/features/auth/components/legal-body.tsx', style: 'line' },
        pb: { file: 'components/terms/terms.contract', find: 'text block.text class=b2' },
      },
      {
        name: '표 카드',
        fo: { file: 'src/features/auth/components/legal-table.tsx', style: 'card' },
        pb: { file: 'components/terms/terms.contract', find: 'testId=`terms-table-${block.id}`' },
      },
      {
        name: '표 줄',
        fo: { file: 'src/features/auth/components/legal-table.tsx', style: 'row' },
        pb: { file: 'components/terms/terms.contract', find: 'column gap=4 padding="14px 0"' },
      },
      {
        name: '표 설명',
        fo: { file: 'src/features/auth/components/legal-table.tsx', style: 'detail' },
        pb: { file: 'components/terms/terms.contract', find: 'text d class=c1' },
      },
    ],
  },
  {
    key: 'doc-viewer',
    title: '서류 보기',
    pairs: [
      {
        name: '종이',
        light: true,
        // The pages column holds the first page 6 from the sides and 4 down.
        fo: {
          file: 'src/features/my/components/resume-paper.tsx',
          style: 'firstPage',
          args: WINDOW,
          outer: { file: 'src/features/my/components/resume-paper.tsx', style: 'pages' },
        },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'background-color="push.paper" border-radius=3' },
        unjudged: {
          width: {
            fo: '100%',
            pb: '없음',
            why: "fo-mobile's page is 100% of the pages column that insets it 6; push-bot's page stretches inside its own 6 margins: the same width",
          },
        },
      },
      {
        name: '이름',
        light: true,
        fo: { file: 'src/features/my/components/resume-paper.tsx', style: 'name' },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'text d.name' },
      },
      {
        name: '연락처',
        light: true,
        fo: { file: 'src/features/my/components/resume-paper.tsx', style: 'contact' },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'text d.contact' },
        unjudged: {
          minHeight: {
            fo: '0',
            pb: '19.5',
            why: 'an empty RN Text keeps its 19.5 line; an empty CSS text has no height, so push-bot sets the line as its minimum',
          },
        },
      },
      {
        name: '소개',
        light: true,
        fo: { file: 'src/features/my/components/resume-paper.tsx', style: 'intro' },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'text keepWords(d.intro)' },
      },
      {
        name: '경력 제목',
        light: true,
        fo: { file: 'src/features/my/components/resume-paper.tsx', style: 'careerTitle' },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'text `${c.company} · ${c.role} ${c.period}`' },
      },
      {
        name: '경력 내용',
        light: true,
        fo: { file: 'src/features/my/components/resume-paper.tsx', style: 'careerBody' },
        pb: { file: 'screens/materials/doc-viewer.contract', find: 'text keepWords(c.bullets)' },
      },
    ],
  },
  {
    key: 'notifications',
    title: '알림',
    expect: ['알림', '모두 읽음'],
    fo: ['알림'],
    pb: ['알림'],
    pairs: [
      {
        name: '묶음 제목',
        fo: { file: 'src/features/notifications/components/notification-group-header.tsx', style: 'header' },
        pb: { file: 'screens/bots/notifications.contract', find: 'text n.group', when: { 'i == 0': false } },
      },
      {
        name: '줄',
        fo: { file: 'src/features/notifications/components/notification-row.tsx', style: 'row' },
        pb: { file: 'screens/bots/notifications.contract', find: 'testId=`notification-${n.id}`' },
        unjudged: {
          width: { fo: '없음', pb: '100%', why: "a button does not stretch in CSS; fo-mobile's row stretches across the list by default (alignItems stretch)" },
        },
      },
      {
        name: '줄 본문 묶음',
        fo: { file: 'src/features/notifications/components/notification-row.tsx', style: 'body' },
        pb: { file: 'screens/bots/notifications.contract', find: 'column flex=1 min-width=0 gap=4' },
      },
      {
        name: '줄 제목',
        fo: { file: 'src/features/notifications/components/notification-row.tsx', style: 'title' },
        pb: { file: 'screens/bots/notifications.contract', find: 'text n.title' },
      },
      {
        name: '안 읽음 점',
        fo: { file: 'src/features/notifications/components/notification-row.tsx', style: ['dot', 'dotUnread'] },
        pb: { file: 'screens/bots/notifications.contract', find: 'column width=8 height=8 border-radius=6', when: { 'n.unread': true } },
      },
    ],
  },
  {
    // fo-mobile has no Bot applications screen; the Push app's 홈 > 내 활동 > 지원활동 is the list push-bot copies.
    key: 'applications',
    title: '지원함',
    expect: ['지원한 공고', '모아페이', '도토리증권'],
    fo: ['내 활동'],
    pb: ['지원함'],
    pairs: [
      {
        name: '줄',
        fo: { file: 'src/features/my/components/row.tsx', style: 'row' },
        pb: { file: 'screens/applications/home.contract', find: 'testId=`application-${r.id}`' },
      },
      {
        name: '로고',
        fo: { file: 'src/features/my/components/logo.tsx', style: 'box', scope: { size: 'src/features/my/constants.ts#LOGO_LAYOUT.defaultSize' } },
        pb: { file: 'screens/applications/home.contract', find: 'column width=48 height=48 align-items="center"' },
        unjudged: {
          backgroundColor: {
            fo: 't1 #16191D / #F3F4F6',
            pb: '`r.brand`',
            why: "@push/shared brandColor(name) picks from BOARD_PALETTE by the name's char sum; push-bot's domain/applications.ts is its copy, and domain/applications.test.ts pins push-fe's colors for the mock companies",
          },
        },
      },
      {
        name: '공고 제목',
        fo: { file: 'src/features/my/components/activity-applications.tsx', tag: 'Text', near: 'styles.body' },
        pb: { file: 'screens/applications/home.contract', find: 'testId=`application-title-${r.id}`' },
      },
      {
        name: '회사·날짜',
        fo: { file: 'src/features/my/components/activity-applications.tsx', tag: 'Text', near: '<Text v="c1"' },
        pb: { file: 'screens/applications/home.contract', find: 'text r.meta' },
      },
      {
        name: '단계 배지',
        fo: { file: 'src/shared/components/badge.tsx', style: 'badge', args: { minWidth: undefined } },
        pb: { file: 'screens/applications/home.contract', find: 'row align-items="center" justify-content="center" min-height=22', when: { 'r.solid': false } },
      },
      {
        name: '배지 글자',
        // The label, not the glyph before it.
        fo: { file: 'src/shared/components/badge.tsx', style: 'ink', near: ') : null}' },
        pb: { file: 'screens/applications/home.contract', find: 'testId=`application-badge-${r.id}`', when: { 'r.solid': false } },
      },
    ],
  },
]
