#![forbid(unsafe_code)]

pub mod app;
pub mod features;
pub mod shared;

#[allow(dead_code, clippy::all)]
mod shapes {
    include!(concat!(env!("OUT_DIR"), "/shapes.rs"));
}

use exact_runner::{Answer, Changed, DataError, DataSource, Dispatch, InFlight, Outcome, Overlaid, Store, Target, Value, Write};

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
    "agreeTermsEarly",
    "termsUpdateSeen",
    "legalLinks",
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
    "docMarks",
    "docName",
    "docListed",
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
    "application",
    "applicationSent",
    "withdrawApplication",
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
    "chatDraft",
    "chatSaveDraft",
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
    "codeFlag",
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
    "codeDropFile",
    "codeDraft",
    "codeSaveDraft",
    "codeClearDraft",
    "codeDelete",
    "codeKeys",
    "codeKeyRuns",
    "codeKeyDelete",
    "codeKeySave",
    "codeKeyNotice",
    "codeCost",
    "codeKeyAgree",
    "githubIntegration",
    "githubInstall",
    "githubAuthorize",
    "githubRepos",
    "githubDisconnect",
];

pub struct PushBot(Runtime, Changed);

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
        PushBot(Runtime::new(App::new(base_url(API_ORIGIN), keys, expo)), Changed::default())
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
            "\nnet.fetch https://exp.host\nnet.fetch https://itunes.apple.com\nauth.session https://accounts.google.com\nauth.session https://github.com\nauth.session https://api.notion.com\nauth.callback push://auth/callback\nauth.callback push://integrations/github/callback\nauth.callback push://integrations/google/callback\nauth.callback push://integrations/notion/callback\nauth.callback push://integrations/drive/callback\nauth.apple app.push.bot\ndevice.notifications purpose.notifications\ndevice.push\ndevice.local-auth purpose.vault\nsecret.keep session\nsecret.keep invite\nsecret.keep push-token\nsecret.keep notice\nsecret.keep transfer-notice\nsecret.keep legal\nsecret.keep terms-seen\nfs.read app:/data/list-cache\nfs.write app:/data/list-cache\nfs.read app:/data/diagnostics\nfs.write app:/data/diagnostics\nfs.read app:/data/crash\nfs.write app:/data/crash\nfs.read app:/data/drafts\nfs.write app:/data/drafts\nfs.read app:/tmp/picked\nfs.read app:/cache/share\nfs.write app:/cache/share\nfs.read app:/cache/preview\nfs.write app:/cache/preview\nclipboard.read"
        )
    }

    fn changes(&mut self, changed: Changed) {
        self.1 = changed;
    }

    fn configure_storage(&mut self, data: std::path::PathBuf, _cache: std::path::PathBuf, _temporary: std::path::PathBuf) -> Result<(), DataError> {
        app::crash::configure(data);
        Ok(())
    }

    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "termsDocument" => {
                let kind = args.first().and_then(Value::as_str).unwrap_or_default();
                let known = match args.get(1) {
                    Some(Value::Option(inner)) => inner.as_deref(),
                    other => other,
                };
                let known = known.and_then(Value::as_str).unwrap_or_default();
                let (version, effective_on) = features::auth::shown_version(&self.0.app, kind, known);
                Ok(features::terms::terms_document(args, &version, effective_on.as_deref()))
            }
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
        self.0.app.take_user(store);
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
                self.1.topic(GATE_TOPIC);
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
            self.1.topic(UPDATE_TOPIC);
        }
        if self.0.app.gate.revision != gate {
            self.1.topic(GATE_TOPIC);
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
            self.1.topic(UPDATE_TOPIC);
        }
        if self.0.app.gate.revision != gate {
            self.1.topic(GATE_TOPIC);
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
            matches!(target, Target::Sent(UNTARGETED, _))
                || matches!(
                    source,
                    "codeDelete" | "codeKeyDelete" | "codeKeySave" | "codeKeyAgree" | "codeUpload" | "codeStop"
                )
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

#[cfg(test)]
mod iphone_storage_tests {
    use super::*;
    use crate::shared::testing::reply;
    use exact_runner::Request;
    use serde_json::json;

    const TARGET: Target = Target::Resource(0);

    struct Phone {
        bot: PushBot,
        store: Store,
        source: &'static str,
        args: [Value; 3],
    }

    impl Phone {
        fn new(source: &'static str) -> Phone {
            let store = app::world::World::new(&app::world::signed_in(), |_| None).store;
            let mut bot = PushBot::default();
            bot.0.app.user_id = "u1".into();
            let args = [Value::str("all"), Value::str(""), Value::Number(0.0)];
            Phone { bot, store, source, args }
        }

        fn ask(&mut self) -> Request {
            match self.bot.answer_for(TARGET, &mut self.store, self.source, &self.args).unwrap() {
                Answer::Later(request) => request,
                other => panic!("{} did not start with a request: {other:?}", self.source),
            }
        }

        fn forgotten_as_the_iphone_names_reads(&mut self, reads: usize) {
            let unnamed = InFlight {
                target: TARGET,
                source: self.source,
                args: &self.args,
                fetch: None,
                continuation: None,
                call: None,
            };
            self.bot.forgotten(&self.store, &vec![unnamed; reads]);
        }

        fn read(&mut self) -> Result<Option<Answer>, DataError> {
            let nothing = Outcome::Storage(b"null".to_vec());
            self.bot.parse_fetch_for(TARGET, None, &mut self.store, self.source, &self.args, nothing)
        }

        fn fetched(&mut self) -> Option<u64> {
            loop {
                match self.read().unwrap() {
                    Some(Answer::Later(next)) if next.storage.is_none() => return next.fetch,
                    Some(Answer::Later(_)) => {}
                    other => panic!("{} stopped at {other:?}", self.source),
                }
            }
        }
    }

    fn survives(source: &'static str) {
        let mut phone = Phone::new(source);
        assert!(phone.ask().storage.is_some());
        phone.forgotten_as_the_iphone_names_reads(1);
        assert_eq!(phone.fetched(), Some(0));
    }

    #[test]
    fn a_started_app_takes_the_account_of_the_saved_session() {
        let session = r#"{"accessToken":"a","refreshToken":"r","accessExpiresAt":1,"userId":"u7"}"#.to_string();
        let mut store = app::world::World::new(&[("session", session)], |_| None).store;
        let mut bot = PushBot::default();
        let _ = bot.answer_for(TARGET, &mut store, "setTimeOffset", &[Value::Number(0.0)]);
        assert_eq!(bot.0.app.user_id, "u7");
    }

    #[test]
    fn materials_survives_a_read_named_without_tokens_as_the_iphone_wrapper_does() {
        survives("materials");
    }

    #[test]
    fn applications_survives_a_read_named_without_tokens_as_the_iphone_wrapper_does() {
        survives("applications");
    }

    #[test]
    fn me_waiting_for_a_token_refresh_stays_once_its_turn_is_dispatched() {
        let mut phone = Phone::new("meProfile");
        let (refreshing, waiting) = (Target::Resource(1), Target::Resource(2));
        let mut ask = |phone: &mut Phone, target| phone.bot.answer_for(target, &mut phone.store, "meProfile", &[]).unwrap();
        ask(&mut phone, refreshing);
        ask(&mut phone, waiting);
        let mut land = |phone: &mut Phone, target, fetch, outcome| phone.bot.parse_fetch_for(target, fetch, &mut phone.store, "meProfile", &[], outcome);
        let expired = || reply(401, json!({ "error": { "code": "UNAUTHORIZED" } }));
        let refresh = match land(&mut phone, refreshing, Some(0), expired()).unwrap() {
            Some(Answer::Later(request)) => request,
            other => panic!("no refresh: {other:?}"),
        };
        assert!(matches!(land(&mut phone, waiting, Some(1), expired()), Ok(Some(Answer::Later(held))) if held.continuation.is_some()));
        let tokens = reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } }));
        land(&mut phone, refreshing, refresh.fetch, tokens).unwrap();
        assert_eq!(phone.bot.release(&phone.store).len(), 1);
        let still = |target| InFlight {
            target,
            source: "meProfile",
            args: &[],
            fetch: None,
            continuation: None,
            call: None,
        };
        let out = InFlight {
            fetch: Some(0),
            ..still(refreshing)
        };
        phone.bot.forgotten(&phone.store, &[out, still(waiting)]);
        let again = land(&mut phone, waiting, None, Dispatch::again_outcome());
        assert!(
            matches!(again, Ok(Some(Answer::Later(ref request))) if request.url.ends_with("/me/profile")),
            "{again:?}"
        );
    }

    #[test]
    fn a_read_that_was_let_go_is_cancelled() {
        let mut phone = Phone::new("materials");
        phone.ask();
        phone.forgotten_as_the_iphone_names_reads(0);
        assert!(phone.read().is_err());
    }

    #[test]
    fn the_answer_reaches_the_newer_of_two_reads() {
        let mut phone = Phone::new("materials");
        phone.ask();
        phone.ask();
        assert_eq!(phone.fetched(), Some(1));
    }

    #[test]
    fn one_unnamed_flight_keeps_one_read_and_two_keep_both() {
        let mut phone = Phone::new("materials");
        phone.ask();
        phone.ask();
        phone.forgotten_as_the_iphone_names_reads(2);
        assert_eq!(phone.bot.0.running_count(), 2);
        phone.forgotten_as_the_iphone_names_reads(1);
        assert_eq!(phone.bot.0.running_count(), 1);
        assert_eq!(phone.fetched(), Some(1));
    }

    fn two_profile_reads() -> Phone {
        let mut phone = Phone::new("meProfile");
        assert_eq!(phone.ask().fetch, Some(0));
        assert_eq!(phone.ask().fetch, Some(1));
        phone
    }

    fn forgotten_with(phone: &mut Phone, fetches: &[Option<u64>]) {
        let flights: Vec<_> = fetches
            .iter()
            .map(|fetch| InFlight {
                target: TARGET,
                source: phone.source,
                args: &phone.args,
                fetch: *fetch,
                continuation: None,
                call: None,
            })
            .collect();
        phone.bot.forgotten(&phone.store, &flights);
    }

    #[test]
    fn an_api_read_named_without_its_id_stays_and_a_let_go_one_is_cancelled() {
        let mut phone = two_profile_reads();
        forgotten_with(&mut phone, &[None, None]);
        assert_eq!(phone.bot.0.running_count(), 2);
        forgotten_with(&mut phone, &[None]);
        assert_eq!(phone.bot.0.running_count(), 1);
        forgotten_with(&mut phone, &[]);
        assert_eq!(phone.bot.0.running_count(), 0);
    }

    #[test]
    fn a_named_flight_does_not_use_up_the_unnamed_one() {
        for fetches in [[Some(1), None], [None, Some(1)], [Some(0), None], [None, Some(0)]] {
            let mut phone = two_profile_reads();
            forgotten_with(&mut phone, &fetches);
            assert_eq!(phone.bot.0.running_count(), 2, "{fetches:?}");
        }
    }
}
