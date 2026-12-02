export type ApiEnv = 'staging' | 'production'

export const API_BASE_URLS: Record<ApiEnv, string> = {
  staging: 'https://push-be-staging.youngjoon568.workers.dev/api/v1',
  production: 'https://push-be.youngjoon568.workers.dev/api/v1',
}

export const apiEnvOf = (value: string | undefined): ApiEnv => (value === 'production' ? 'production' : 'staging')
