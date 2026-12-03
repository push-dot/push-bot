import type { Result, Sources } from '../../app.contract.d.ts'
import { jobSourceUrl } from '../../data/api/jobs'
import { createApplicationsFeed } from '../../data/applications-feed'
import { servicesFor } from '../../data/runtime'

let feed: ReturnType<typeof createApplicationsFeed> | null = null

const feedOf = (store: Parameters<typeof servicesFor>[0]) => {
  if (feed === null) {
    const { api, sessions } = servicesFor(store)
    const created = createApplicationsFeed(api)
    sessions.onSignInOrOut(created.clear)
    feed = created
  }
  return feed
}

export const applicationsSources = {
  applications: ([epoch], store): Promise<Result<'applications'>> => feedOf(store).load(epoch),
  jobLink: async ([jobId], store) => ({ url: await jobSourceUrl(servicesFor(store).api, jobId) }),
  moreApplications: ([epoch], store): Promise<Result<'moreApplications'>> => feedOf(store).more(epoch),
} satisfies Partial<Sources>
