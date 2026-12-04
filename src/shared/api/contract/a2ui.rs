#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A2uiVersion {
    V1,
    V091,
}

impl A2uiVersion {
    pub const ALL: [A2uiVersion; 2] = [A2uiVersion::V1, A2uiVersion::V091];

    pub fn as_str(self) -> &'static str {
        match self {
            A2uiVersion::V1 => "1.0",
            A2uiVersion::V091 => "v0.9.1",
        }
    }

    pub fn of(value: &str) -> Option<A2uiVersion> {
        A2uiVersion::ALL.into_iter().find(|v| v.as_str() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A2uiKind {
    Approval,
    Choice,
    Plan,
    Paper,
    Todo,
    Diff,
    Fit,
    Result,
}

impl A2uiKind {
    pub const ALL: [A2uiKind; 8] = [
        A2uiKind::Approval,
        A2uiKind::Choice,
        A2uiKind::Plan,
        A2uiKind::Paper,
        A2uiKind::Todo,
        A2uiKind::Diff,
        A2uiKind::Fit,
        A2uiKind::Result,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            A2uiKind::Approval => "approval",
            A2uiKind::Choice => "choice",
            A2uiKind::Plan => "plan",
            A2uiKind::Paper => "paper",
            A2uiKind::Todo => "todo",
            A2uiKind::Diff => "diff",
            A2uiKind::Fit => "fit",
            A2uiKind::Result => "result",
        }
    }

    pub fn of(value: &str) -> Option<A2uiKind> {
        A2uiKind::ALL.into_iter().find(|k| k.as_str() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A2uiResultActionId {
    Apply,
    Convert,
    View,
    RetrySave,
}

impl A2uiResultActionId {
    pub const ALL: [A2uiResultActionId; 4] = [
        A2uiResultActionId::Apply,
        A2uiResultActionId::Convert,
        A2uiResultActionId::View,
        A2uiResultActionId::RetrySave,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            A2uiResultActionId::Apply => "apply",
            A2uiResultActionId::Convert => "convert",
            A2uiResultActionId::View => "view",
            A2uiResultActionId::RetrySave => "retry_save",
        }
    }

    pub fn of(value: &str) -> Option<A2uiResultActionId> {
        A2uiResultActionId::ALL.into_iter().find(|a| a.as_str() == value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A2uiAnswerContext {
    pub option_id: String,
    pub option_ids: Option<Vec<String>>,
}
