import { isWebUrl } from '../../domain/materials'
import type { ApiClient } from './client'

/**
 * push-be `GET jobs/:id`: the link a job was made from. An application made from a pasted or imported job has no posting
 * to open, so this link (opened in the browser, as fo-mobile's 원문 link is) is all it has. '' when there is none or it is not an http(s) address.
 */
export const jobSourceUrl = async (api: ApiClient, jobId: string): Promise<string> => {
  try {
    const job = await api.get<{ sourceUrl?: string | null }>(`jobs/${encodeURIComponent(jobId)}`)
    return job.sourceUrl && isWebUrl(job.sourceUrl) ? job.sourceUrl : ''
  } catch {
    return ''
  }
}
