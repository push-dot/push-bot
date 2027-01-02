use super::{flow, invalid, ok, refused, reply_value_in, text};
use crate::app::diagnostics::{failure_code, note_sign_in, SignInLog};
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::seq::Then;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::auth::{apple_authorization_code, apple_request, status_of, AccountDeleted, AppleCode, BotAccessStatus, Provider, SignOut};
use crate::features::my::api::{
    delete_me, get_auth_me, get_bot_access, get_contact, get_invites, get_me, get_phone, post_invite, post_phone_send, post_phone_verify,
};
use crate::features::my::{invites_left_text_in, phone_text, reply_for_in, to_e164, INVITE_LIMIT};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{list, text as json_text};
use crate::shared::api::errors::ApiFailure;
use crate::shared::api::session::session_of;
use crate::shared::infra::language::app_text;
use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

struct Phone {
    then: Box<dyn FnMut(String) -> Next + Send>,
    asked: u8,
    failed: Box<dyn Fn(&ApiFailure) -> Next + Send>,
}

impl Flow for Phone {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        self.asked += 1;
        if self.asked == 1 {
            return get_contact();
        }
        if self.asked > 2 {
            return match data_of(got) {
                Ok(_) => Next::Done(Reply::Answer(Ok(ok()))),
                Err(f) => (self.failed)(&f),
            };
        }
        match data_of(got) {
            Ok(contact) => {
                let e164 = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                if e164.is_empty() {
                    return (self.failed)(&invalid("PHONE_MISSING"));
                }
                (self.then)(e164)
            }
            Err(f) => (self.failed)(&f),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Delete {
    Contact,
    Verify,
    Provider,
    Apple,
    Remove,
    Forget,
}

pub(super) struct DeleteAccount {
    pub(super) code: String,
    pub(super) step: Delete,
    pub(super) forget: AccountDeleted,
    pub(super) apple: bool,
}

impl DeleteAccount {
    fn error(message: &str) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::ReplyShapes {
            ok: false,
            error: message.into(),
        }
        .to_value())))
    }
}

impl Flow for DeleteAccount {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let answer = |v: Value| Next::Done(Reply::Answer(Ok(v)));
        match self.step {
            Delete::Contact if got == Got::Start => get_contact(),
            Delete::Contact => match data_of(got) {
                Ok(contact) => {
                    let phone = to_e164(&contact.as_ref().map(|c| json_text(c, "phone")).unwrap_or_default());
                    if phone.is_empty() {
                        return answer(reply_value_in(
                            app,
                            Some(&invalid("PHONE_MISSING")),
                            "my.reply.deleteFailed",
                            "auth.otp.invalid",
                        ));
                    }
                    self.step = Delete::Verify;
                    post_phone_verify(&phone, &self.code)
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "auth.otp.invalid")),
            },
            Delete::Verify => match data_of(got).and_then(|v| session_of(&v.unwrap_or_default(), now)) {
                Ok(session) => {
                    let _ = app.auth.sessions.renew(store, session);
                    self.step = Delete::Provider;
                    get_me()
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "auth.otp.invalid")),
            },
            Delete::Provider => match data_of(got) {
                Ok(me) => {
                    let provider = me.as_ref().map(|v| json_text(v, "provider")).unwrap_or_default();
                    if provider != "apple" {
                        self.step = Delete::Remove;
                        return delete_me(None);
                    }
                    let nonce = app.auth.key(store);
                    match apple_request(&nonce) {
                        Some(request) => {
                            self.step = Delete::Apple;
                            Next::Need(Need::Native(request))
                        }
                        None => {
                            note_sign_in(app, "request", "", None);
                            Self::error(&app_text(app, "my.delete.appleFailed", &[]))
                        }
                    }
                }
                Err(f) => answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "my.reply.later")),
            },
            Delete::Apple => match got {
                Got::Native(outcome) => match apple_authorization_code(app, &outcome) {
                    AppleCode::Code(code) => {
                        self.step = Delete::Remove;
                        self.apple = true;
                        delete_me(Some(&code))
                    }
                    AppleCode::Cancelled => Self::error(&app_text(app, "my.delete.appleCancelled", &[])),
                    AppleCode::Failed => Self::error(&app_text(app, "my.delete.appleFailed", &[])),
                },
                _ => {
                    note_sign_in(app, "request", "", None);
                    Self::error(&app_text(app, "my.delete.appleFailed", &[]))
                }
            },
            Delete::Remove => match data_of(got) {
                Ok(_) => {
                    self.step = Delete::Forget;
                    match self.forget.step(app, store, now, Got::Start) {
                        Next::Done(_) => answer(ok()),
                        need => need,
                    }
                }
                Err(f) => {
                    if self.apple {
                        note_sign_in(app, "server", &failure_code(&f), None);
                    }
                    answer(reply_value_in(app, Some(&f), "my.reply.deleteFailed", "my.reply.later"))
                }
            },
            Delete::Forget => match self.forget.step(app, store, now, got) {
                Next::Done(_) => answer(ok()),
                need => need,
            },
        }
    }
}

struct Invites {
    step: u8,
    admitted: bool,
    left: f64,
}

impl Flow for Invites {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let done = |admitted: bool, left: f64, links: Vec<shapes::MyInviteLink>| {
            Next::Done(Reply::Answer(Ok(shapes::MyInvites {
                loaded: true,
                admitted,
                left,
                left_text: invites_left_text_in(&app.language, left),
                links,
            }
            .to_value())))
        };
        match self.step {
            0 => {
                self.step = 1;
                get_bot_access()
            }
            1 => match data_of(got) {
                Ok(access) => {
                    let access = access.unwrap_or_default();
                    self.admitted = status_of(&access) == BotAccessStatus::Admitted;
                    self.left = access
                        .get("invitesLeft")
                        .and_then(Json::as_f64)
                        .unwrap_or_default()
                        .min(INVITE_LIMIT as f64)
                        .max(0.0);
                    if !self.admitted {
                        return done(false, self.left, vec![]);
                    }
                    self.step = 2;
                    get_invites()
                }
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
            _ => match data_of(got) {
                Ok(links) => done(
                    true,
                    self.left,
                    list(links.as_ref(), |l| {
                        Some(shapes::MyInviteLink {
                            code: json_text(l, "code"),
                            url: json_text(l, "url"),
                            used: l.get("usedAt").is_some_and(|u| !u.is_null()),
                        })
                    }),
                ),
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            },
        }
    }
}

pub(super) fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meInvites" => flow(Invites {
            step: 0,
            admitted: false,
            left: 0.0,
        }),
        "meCreateInvite" => flow(Steps::new(vec![post_invite()], |app, _, _, got| {
            Ok(match &got[0] {
                Ok(invite) => shapes::MyInviteReply {
                    ok: true,
                    error: String::new(),
                    url: invite.as_ref().map(|i| json_text(i, "url")).unwrap_or_default(),
                },
                Err(f) => shapes::MyInviteReply {
                    ok: false,
                    error: reply_for_in(&app.language, Some(f), "my.reply.later", "my.reply.later").error,
                    url: String::new(),
                },
            }
            .to_value())
        })),
        "meLogout" => flow(Then::new(SignOut::default(), Steps::new(vec![], |_, _, _, _| Ok(ok())))),
        "meSendCode" => {
            let language = app.language.clone();
            flow(Phone {
                asked: 0,
                then: Box::new(|phone| post_phone_send(&phone)),
                failed: Box::new(move |f| {
                    Next::Done(Reply::Answer(Ok(refused(
                        reply_for_in(&language, Some(f), "my.reply.later", "my.reply.later").error,
                    ))))
                }),
            })
        }
        "meDeleteAccount" => flow(SignInLog::new(DeleteAccount {
            code: text(args, 0),
            step: Delete::Contact,
            forget: AccountDeleted::default(),
            apple: false,
        })),
        "meDeleteWay" => flow(Steps::new(vec![get_phone(), get_auth_me()], |_, _, _, got| {
            let contact = match got.first() {
                Some(Ok(value)) => value.clone(),
                Some(Err(failure)) => return Err(failure.clone()),
                None => return Err(crate::shared::api::errors::malformed_failure(0)),
            };
            let me = match got.get(1) {
                Some(Ok(value)) => value.clone(),
                Some(Err(failure)) => return Err(failure.clone()),
                None => return Err(crate::shared::api::errors::malformed_failure(0)),
            };
            let phone = contact.as_ref().map(|row| json_text(row, "phone")).unwrap_or_default();
            Ok(shapes::MyDeleteWay {
                phone: !to_e164(&phone).is_empty(),
                provider: me.as_ref().map(|row| json_text(row, "provider")).unwrap_or_default(),
            }
            .to_value())
        })),
        "meDeleteAccountWith" => match Provider::from_name(&text(args, 0)) {
            Some(provider @ (Provider::Apple | Provider::Google)) => flow(SignInLog::new(super::delete_with::DeleteWith::new(provider))),
            _ => Some(Err(super::data_failed("unknown delete provider"))),
        },
        "mePhone" => flow(Steps::new(vec![get_phone()], |_, _, _, got| {
            let raw = match got.first() {
                Some(Ok(Some(contact))) => json_text(contact, "phone"),
                _ => String::new(),
            };
            Ok(shapes::MyPhone { phone: phone_text(&raw) }.to_value())
        })),
        _ => None,
    }
}
