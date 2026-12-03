import { LEGAL_VERSION } from './legal-version'

export { LEGAL_VERSION }

export type ConsentTerms = {
  version: string | null
  age14At: string | null
  serviceTermsAt: string | null
  privacyAt: string | null
  marketing: boolean
  marketingAt: string | null
}

export type Consent = { referenceData: boolean; updatedAt: string | null; terms?: ConsentTerms }

// Same rule as push-fe api-client needsTerms: missing required terms, or terms signed under an older version, send the person back to consent.
export const needsTerms = (consent: Pick<Consent, 'terms'>, version = LEGAL_VERSION) =>
  !consent.terms?.age14At || !consent.terms.serviceTermsAt || !consent.terms.privacyAt || consent.terms.version !== version
