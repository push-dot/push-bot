use crate::shapes;

pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a) > parts(b)
}

pub struct Picked {
    pub url: String,
    pub version: String,
    pub effective_on: String,
}

pub fn picked(legal: &shapes::LegalDocuments, agreed: &str, kind: &str) -> Picked {
    let behind = !agreed.is_empty() && newer(&legal.version, agreed);
    if let Some(previous) = legal.previous.as_ref().filter(|_| behind) {
        let url = match kind {
            "termsOfService" => Some(&previous.terms_of_service_url),
            "privacyPolicy" => Some(&previous.privacy_policy_url),
            _ => None,
        };
        if let Some(url) = url {
            return Picked {
                url: url.clone(),
                version: previous.version.clone(),
                effective_on: previous.effective_on.clone(),
            };
        }
    }
    let documents = &legal.documents;
    let document = match kind {
        "privacyPolicy" => &documents.privacy_policy,
        "privacyConsent" => &documents.privacy_consent,
        "marketingConsent" => &documents.marketing_consent,
        "paidTerms" => &documents.paid_terms,
        _ => &documents.terms_of_service,
    };
    Picked {
        url: document.url.clone(),
        version: document.version.clone(),
        effective_on: document.effective_on.clone(),
    }
}
