use widget_core::Rect;

/// 离线词典查询结果
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DictEntry {
    pub word: String,
    pub phonetic: Option<String>,
    pub translation: String,
    pub definition: Option<String>,
}

/// AI / 在线语境解释结果
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextExplain {
    pub meaning_in_context: String,
    pub line_translation: Option<String>,
    pub provider_name: String,
    pub alternatives: Vec<String>,
}

/// 候选查词粒度类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateKind {
    Word,
    Phrase,
    Line,
}

/// 浮层内可点击切换的候选词/短语/整行
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermCandidate {
    pub text: String,
    pub screen_rect: Rect,
    pub kind: CandidateKind,
}

/// 异步子模块加载状态
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LoadState<T> {
    #[default]
    Idle,
    Loading,
    Ready(T),
    Error(String),
}

/// 历史与生词记录条目
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryItem {
    pub id: i64,
    pub word: String,
    pub phonetic: Option<String>,
    pub dict_summary: String,
    pub ai_summary: String,
    pub context_line: String,
    pub source_app: String,
    pub starred: bool,
    pub created_at: i64,
    pub screenshot_path: Option<String>,
}
