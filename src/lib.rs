#![forbid(unsafe_code)]

pub mod app;
pub mod features;
pub mod shared;

#[allow(dead_code, clippy::all)]
mod shapes {
    include!(concat!(env!("OUT_DIR"), "/shapes.rs"));
}

use exact_runner::{Answer, DataError, DataSource, Dispatch, InFlight, Native, Outcome, Overlaid, Store, Target, Value, Write};

use crate::app::runtime::Runtime;
use crate::app::{App, GATE_TOPIC, UPDATE_TOPIC};
use crate::shared::infra::constants::EAS_PROJECT_ID;
use crate::shared::infra::expo::Expo;
use crate::shared::infra::http::{base_url, API_ORIGIN};
use crate::shared::utils::constants::SITE_ACTIONS_ENABLED;

pub const RUST_SOURCES: &[&str] = &[
    "termsDocument",
    "siteActions",
    "crashReport",
    "sendCrashReport",
    "dismissCrashReport",
    "debugCrash",
    "access",
    "sendCode",
    "verifyCode",
    "linkPhone",
    "signInWith",
    "agreeTerms",
    "legalDocuments",
    "recheck",
    "signOut",
    "openLink",
    "enterInvite",
    "pushRegister",
    "startupPush",
    "legalGate",
    "agreeConsents",
    "dismissConsent",
    "updateGate",
    "setTimeOffset",
    "bots",
    "botSwatches",
    "botSearch",
    "patchBot",
    "markBotRead",
    "deleteBot",
    "botProfile",
    "botLimitTitles",
    "newSearch",
    "createBot",
    "createBotConsented",
    "newBotOpened",
    "takeCreateOutcome",
    "revokeSite",
    "currentNotice",
    "dismissNotice",
    "botRoutines",
    "deleteRoutine",
    "agenda",
    "moreAgenda",
    "setTaskStatus",
    "suggestionAction",
    "suggestionOutcome",
    "meHome",
    "meSetTalk",
    "meMemories",
    "meMemoryTopics",
    "meRemoveMemoryTopic",
    "meEditMemory",
    "meRemoveMemory",
    "meClearMemories",
    "meClearConversationMemories",
    "meProfile",
    "meProfiles",
    "meSaveProfile",
    "meSaveCareers",
    "meInvites",
    "meCreateInvite",
    "meSettings",
    "meSetConversationMemory",
    "meAiTransfer",
    "meSetAiTransfer",
    "meAgreeAiTransfer",
    "meSetMarketing",
    "meSetProductUpdates",
    "meSetNotify",
    "meLogout",
    "meSendCode",
    "meDeleteAccount",
    "mePhone",
    "meDesk",
    "meGoogleIntegration",
    "meGoogleReconnect",
    "meGoogleSync",
    "meGoogleDisconnect",
    "connectionConsent",
    "connectionConsentGrant",
    "setConnectionConsentGrant",
    "consumeConnectionConsent",
    "clearConnectionConsent",
    "notionIntegration",
    "notionConnect",
    "notionDisconnect",
    "notionSearch",
    "notionSavePages",
    "notionImportPage",
    "notionDeletePage",
    "driveIntegration",
    "driveConnect",
    "driveImport",
    "driveRemoveFile",
    "driveDisconnect",
    "feedbackScreenshot",
    "feedbackScreenshotClear",
    "meUsage",
    "meUsageCsv",
    "meBilling",
    "mePlans",
    "meFakeBuy",
    "meAccount",
    "meRecover",
    "meSettle",
    "materials",
    "moreMaterials",
    "chatMaterials",
    "docVersions",
    "docVersionDiff",
    "restoreVersion",
    "materialDetail",
    "removeMaterial",
    "restoreMaterial",
    "addLink",
    "linkDraft",
    "titleInfo",
    "botChoices",
    "stageAttachment",
    "docView",
    "docName",
    "docPreview",
    "docShareLink",
    "docShareRevoke",
    "setBaseDoc",
    "renameDoc",
    "duplicateDoc",
    "convertDoc",
    "careerEvidence",
    "careerEvidenceItem",
    "saveCareerEvidence",
    "archiveCareerEvidence",
    "applications",
    "moreApplications",
    "saveFile",
    "previewFile",
    "dropPreview",
    "uploadFile",
    "scanProgress",
    "cancelScan",
    "a2uiView",
    "a2uiPreviewFrame",
    "a2uiPreviewAnswered",
    "chatLocal",
    "chatPlaceholder",
    "chatVaultRequest",
    "chatVaultFetchRequest",
    "chatVaultSubmit",
    "chatVaultCancel",
    "chatVaultUse",
    "chatVaultPending",
    "chatMentionAt",
    "chatMentionLists",
    "chatQuickStart",
    "chatQuickStartSend",
    "chatThread",
    "chatSend",
    "chatResend",
    "chatConsentDeclined",
    "dismissTransferNotice",
    "chatRetryAnswer",
    "chatReconnectTick",
    "chatReread",
    "chatWriteDiagnostics",
    "chatAnswer",
    "chatHandover",
    "chatEvidenceAnswer",
    "chatCardEdit",
    "chatFlush",
    "chatStop",
    "chatClear",
    "chatGrant",
    "chatOlder",
    "chatMarked",
    "chatReadClipboard",
    "chatBot",
    "chatCredits",
    "chatConsent",
    "chatMatches",
    "chatStaged",
    "chatUnstage",
    "chatNoticeSeen",
    "chatReturnedSeen",
    "chatChips",
    "chatQuick",
    "chatQuickCached",
    "chatQuickWarm",
    "chatCopiedLink",
    "chatMentions",
    "chatMention",
    "chatAttach",
    "chatPostingLink",
    "chatPickList",
    "chatConvert",
    "chatChangeOpen",
    "chatChange",
    "chatReport",
    "chatDraftAdd",
    "chatDraftTake",
    "chatOpenReview",
    "chatReview",
    "chatOpenFile",
    "chatFile",
    "profileChanges",
    "undoProfileChange",
    "vaultList",
    "vaultDelete",
    "vaultDisconnect",
    "codePlugins",
    "codePluginInstall",
    "codePluginEnable",
    "codePluginDisable",
    "codePluginUninstall",
    "codeSessions",
    "codeConsents",
    "codeModels",
    "codeLimits",
    "codeThread",
    "codeSend",
    "codeStop",
    "codeFiles",
    "codePublish",
    "codeApprove",
    "codeDiscard",
    "codeActionApprove",
    "codeActionDiscard",
    "codeRetrySession",
    "codeUpload",
    "codeScanProgress",
    "codeCancel",
    "codeDraft",
    "codeSaveDraft",
    "codeClearDraft",
    "codeDelete",
    "githubIntegration",
    "githubInstall",
    "githubAuthorize",
    "githubRepos",
    "githubDisconnect",
];

pub struct PushBot(Runtime, Native);

fn eas_project_id(from_env: &str) -> String {
    if from_env.is_empty() {
        EAS_PROJECT_ID.into()
    } else {
        from_env.into()
    }
}

impl Default for PushBot {
    fn default() -> PushBot {
        let expo = Expo {
            project_id: eas_project_id(env!("PUSH_BOT_EAS_PROJECT_ID")),
            development: env!("APNS_SANDBOX") == "1",
        };
        let keys = shared::infra::http::request_keys();
        app::crash::install();
        PushBot(Runtime::new(App::new(base_url(API_ORIGIN), keys, expo)), Native::default())
    }
}

fn library(source: &str, args: &[Value]) -> Option<Result<app::runtime::Start, DataError>> {
    features::materials::flow(source, args)
        .or_else(|| features::applications::flow(source, args))
        .or_else(|| features::files::flow(source, args))
        .map(|flow| Ok(app::runtime::Start::Flow(flow)))
}

fn shape(language: &str, source: &str, reply: app::flow::Reply) -> Result<Value, DataError> {
    if features::github::SOURCES.contains(&source) {
        features::github::shape(reply)
    } else if features::bots::SOURCES.contains(&source) {
        features::bots::shape(reply)
    } else if features::my::SOURCES.contains(&source) {
        features::my::shape(reply)
    } else if features::billing::SOURCES.contains(&source) {
        features::billing::shape(reply)
    } else if features::code::SOURCES.contains(&source) {
        features::code::shape(reply)
    } else if features::vault::SOURCES.contains(&source) {
        features::vault::shape(language, reply)
    } else if features::chat::SOURCES.contains(&source) {
        features::chat::shape(reply)
    } else if features::materials::SOURCES.contains(&source) || features::applications::SOURCES.contains(&source) || features::files::SOURCES.contains(&source)
    {
        match reply {
            app::flow::Reply::Answer(answer) => answer.map_err(|f| features::auth::failed(&f.message)),
            _ => Err(features::auth::failed("not a library answer")),
        }
    } else {
        features::auth::shape(reply)
    }
}

const UNTARGETED: usize = usize::MAX;

fn untargeted(source: &str, args: &[Value]) -> Target {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    format!("{args:?}").hash(&mut hasher);
    Target::Sent(UNTARGETED, hasher.finish())
}

impl DataSource for PushBot {
    fn grants(&self) -> &str {
        concat!(
            "net.fetch ",
            env!("PUSH_BOT_API_ORIGIN"),
            "\nnet.fetch https://exp.host\nnet.fetch https://itunes.apple.com\nauth.session https://accounts.google.com\nauth.session https://github.com\nauth.session https://api.notion.com\nauth.callback push://auth/callback\nauth.callback push://integrations/github/callback\nauth.callback push://integrations/google/callback\nauth.callback push://integrations/notion/callback\nauth.callback push://integrations/drive/callback\nauth.apple app.push.bot\ndevice.notifications purpose.notifications\ndevice.push\ndevice.local-auth purpose.vault\nsecret.keep session\nsecret.keep invite\nsecret.keep push-token\nsecret.keep notice\nsecret.keep transfer-notice\nfs.read app:/data/list-cache\nfs.write app:/data/list-cache\nfs.read app:/data/diagnostics\nfs.write app:/data/diagnostics\nfs.read app:/data/crash\nfs.write app:/data/crash\nfs.read app:/data/drafts\nfs.write app:/data/drafts\nfs.read app:/tmp/picked\nfs.read app:/cache/share\nfs.write app:/cache/share\nfs.read app:/cache/preview\nfs.write app:/cache/preview\nclipboard.read"
        )
    }

    fn native(&self) -> Option<Native> {
        Some(self.1.clone())
    }

    fn configure_storage(&mut self, data: std::path::PathBuf, _cache: std::path::PathBuf, _temporary: std::path::PathBuf) -> Result<(), DataError> {
        app::crash::configure(data);
        Ok(())
    }

    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "termsDocument" => Ok(features::terms::terms_document(args)),
            "siteActions" => Ok(shapes::ContractValue::to_value(&shapes::SiteActions { enabled: SITE_ACTIONS_ENABLED })),
            _ => features::a2ui::answer(shared::infra::language::app_language(&self.0.app), source, args)
                .unwrap_or_else(|| Err(DataError::UnknownSource(source.into()))),
        }
    }

    fn answer(&mut self, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        self.answer_for(untargeted(source, args), store, source, args)
    }

    fn parse(&mut self, store: &mut Store, source: &str, args: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        self.parse_for(untargeted(source, args), store, source, args, outcome)
    }

    fn answer_for(&mut self, target: Target, store: &mut Store, source: &str, args: &[Value]) -> Result<Answer, DataError> {
        if source == "setTimeOffset" {
            let minutes = args.first().and_then(Value::as_number).unwrap_or(f64::NAN);
            let ok = self.0.app.set_time_offset(minutes, &self.1);
            return Ok(Answer::Now(shapes::ContractValue::to_value(&shapes::Done { ok })));
        }
        if source == "updateGate" {
            let app = &mut self.0.app;
            app.set_client_version(args.get(1).and_then(Value::as_str).unwrap_or_default());
            store.observe_topic(UPDATE_TOPIC);
            let stored = args.first().and_then(Value::as_str).unwrap_or_default();
            let min_version = app.update.effective_min(stored).to_string();
            let required = app.update.required(stored, &app.version);
            return Ok(Answer::Now(shapes::ContractValue::to_value(&shapes::UpdateGate {
                min_version,
                known: app.update.known,
                required,
            })));
        }
        if source == "dismissConsent" {
            let app = &mut self.0.app;
            let revision = app.gate.revision;
            app.gate.clear_consent();
            if app.gate.revision != revision {
                self.1.changed(GATE_TOPIC);
            }
            return Ok(Answer::Now(shapes::ContractValue::to_value(&shapes::Done { ok: true })));
        }
        let app = &mut self.0.app;
        match app::crash::start(app, store, source, args)
            .or_else(|| features::auth::start(app, store, source, args))
            .or_else(|| features::github::start(app, store, source, args))
            .or_else(|| features::bots::start(app, store, source, args))
            .or_else(|| features::my::start(app, store, source, args))
            .or_else(|| features::billing::start(app, store, source, args))
            .or_else(|| features::code::start(app, store, source, args))
            .or_else(|| features::vault::start(app, store, source, args))
            .or_else(|| library(source, args))
            .or_else(|| features::chat::start(app, store, source, args))
        {
            Some(start) => {
                let language = crate::shared::infra::language::app_language(&self.0.app).to_string();
                self.0.start(target, store, source, start?, |source, reply| shape(&language, source, reply))
            }
            None => self.query(source, args).map(Answer::Now),
        }
    }

    fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.0.app.logs)
    }

    fn parse_for(&mut self, target: Target, store: &mut Store, _source: &str, _args: &[Value], outcome: Outcome) -> Result<Answer, DataError> {
        let revision = self.0.app.update.revision;
        let gate = self.0.app.gate.revision;
        let language = crate::shared::infra::language::app_language(&self.0.app).to_string();
        let answer = self.0.parse(target, None, store, outcome, |source, reply| shape(&language, source, reply));
        if self.0.app.update.revision != revision {
            self.1.changed(UPDATE_TOPIC);
        }
        if self.0.app.gate.revision != gate {
            self.1.changed(GATE_TOPIC);
        }
        answer?.ok_or_else(|| DataError::Unavailable("a reply with nothing to answer".into()))
    }

    fn parse_fetch_for(
        &mut self,
        target: Target,
        fetch: Option<u64>,
        store: &mut Store,
        _source: &str,
        _args: &[Value],
        outcome: Outcome,
    ) -> Result<Option<Answer>, DataError> {
        let revision = self.0.app.update.revision;
        let gate = self.0.app.gate.revision;
        let language = crate::shared::infra::language::app_language(&self.0.app).to_string();
        let answer = self.0.parse(target, fetch, store, outcome, |source, reply| shape(&language, source, reply));
        if self.0.app.update.revision != revision {
            self.1.changed(UPDATE_TOPIC);
        }
        if self.0.app.gate.revision != gate {
            self.1.changed(GATE_TOPIC);
        }
        answer
    }

    fn more_for(&mut self, target: Target) -> Vec<exact_runner::Request> {
        self.0.more(target)
    }

    fn overlay(&mut self, source: &str, args: &[Value], answer: &Value, writes: &[Write<'_>]) -> Result<Option<Overlaid>, DataError> {
        Ok(features::bots::overlay(source, args, answer, writes)
            .or_else(|| features::my::overlay(crate::shared::infra::language::app_language(&self.0.app), source, answer, writes)))
    }

    fn dispatch(&mut self, token: u64, _store: &Store) -> Dispatch {
        self.0.dispatch(token)
    }

    fn release(&mut self, store: &Store) -> Vec<(u64, Dispatch)> {
        self.0.released(store)
    }

    fn discard(&mut self, token: u64) {
        self.0.discard(token);
    }

    fn forgotten(&mut self, _store: &Store, in_flight: &[InFlight<'_>]) {
        self.0.forgotten_where(in_flight, |target, source| {
            matches!(target, Target::Sent(UNTARGETED, _)) || matches!(source, "codeDelete" | "codeUpload" | "codeStop")
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eas_project_id_uses_the_build_setting_unless_it_is_empty() {
        assert_eq!(eas_project_id("from-eas-json"), "from-eas-json");
        assert_eq!(eas_project_id(""), EAS_PROJECT_ID);
    }
}
