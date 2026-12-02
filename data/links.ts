// The one place that decides where a posting opens. Screens (applications, bot) call this and
// hand both URLs to the view, which tries `app` first and falls back to `web`.
// shortcut: staging has no web host of its own, so both envs open the production web page; split by env when push-fe publishes one.
const PUSH_WEB_URL = 'https://push-fo-web.youngjoon568.workers.dev'

export type PostingLinks = { app: string; web: string }

export const postingLinks = (postingId: string): PostingLinks => ({
  app: `push://postings/${postingId}`,
  web: `${PUSH_WEB_URL}/postings/${postingId}`,
})

// Push app's job list, for the empty state's 채용공고 보기.
export const jobsLinks = (): PostingLinks => ({ app: 'push://jobs', web: `${PUSH_WEB_URL}/jobs` })

// Push app's posting list, for the materials bookmark tab's 공고 둘러보기.
export const postingsLinks = (): PostingLinks => ({ app: 'push://postings', web: `${PUSH_WEB_URL}/postings` })
