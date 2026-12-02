import type { BotAccess } from '../../domain/bot-access'
import { type Consent, LEGAL_VERSION } from '../../domain/consent'
import type { SessionGrant } from '../../domain/session'
import type { ApiClient } from './client'

export type PhoneCodeSent = { cooldownSeconds: number; expiresAt: string }
export type PhoneVerified = SessionGrant & { created: boolean }

// The client verbs already return the envelope's data.
export const createAuthApi = (api: ApiClient) => ({
  sendPhoneCode: (phone: string) => api.post<PhoneCodeSent>('auth/phone/send', { body: { phone } }),
  verifyPhoneCode: (phone: string, code: string) => api.post<PhoneVerified>('auth/phone/verify', { body: { phone, code } }),
  consents: () => api.get<Consent>('me/consents'),
  // fo-mobile grantReferenceAccess: the reference-data consent, then the setting the Bot's file reads also need.
  grantReference: async () => {
    const consent = await api.put<Consent>('me/consents', { body: { referenceData: true } })
    await api.patch('me/settings', { body: { allowAiReadMyFiles: true } })
    return consent
  },
  agreeTerms: (marketing: boolean) =>
    api.put<Consent>('me/consents/terms', { body: { age14: true, serviceTerms: true, privacy: true, marketing, termsVersion: LEGAL_VERSION } }),
  botAccess: () => api.get<BotAccess>('me/bot-access'),
  applyBotAccess: () => api.post<BotAccess>('me/bot-access'),
  redeemInvite: (code: string) => api.post<BotAccess>('me/bot-access/redeem', { body: { code } }),
})

export type AuthApi = ReturnType<typeof createAuthApi>
