mod blocks;
mod documents;
mod subtitle;
mod table;

pub use blocks::{structure, Structure, TermsArticle, TermsBlock, TermsItem, TermsRow};
pub use documents::{documents, newer_documents, operator, operator_in, Document};
pub use subtitle::{legal_subtitle, Business, LegalOperator};
