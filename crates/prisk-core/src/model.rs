//! Vocabulary shared by every part of the facts document.

/// How a path changed between the merge base and the head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Added => "added",
            Status::Modified => "modified",
            Status::Deleted => "deleted",
            Status::Renamed => "renamed",
            Status::Copied => "copied",
            Status::TypeChanged => "type_changed",
        }
    }
}

/// What a changed path is for, decided from its path alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Code,
    Test,
    Docs,
    Lockfile,
    Manifest,
    Ci,
    Data,
    Generated,
    Vendored,
    Binary,
    Other,
}

impl Role {
    pub const ALL: [Role; 11] = [
        Role::Code,
        Role::Test,
        Role::Docs,
        Role::Lockfile,
        Role::Manifest,
        Role::Ci,
        Role::Data,
        Role::Generated,
        Role::Vendored,
        Role::Binary,
        Role::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Code => "code",
            Role::Test => "test",
            Role::Docs => "docs",
            Role::Lockfile => "lockfile",
            Role::Manifest => "manifest",
            Role::Ci => "ci",
            Role::Data => "data",
            Role::Generated => "generated",
            Role::Vendored => "vendored",
            Role::Binary => "binary",
            Role::Other => "other",
        }
    }
}

/// What the analysis did with a changed path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Disposition {
    Analysed,
    InventoryOnly,
    RoleExcluded,
    UnsupportedLanguage,
    Binary,
    TooLarge,
    BudgetExhausted,
    ParseError,
    Submodule,
    Symlink,
    ObjectUnavailable,
}

impl Disposition {
    pub const ALL: [Disposition; 11] = [
        Disposition::Analysed,
        Disposition::InventoryOnly,
        Disposition::RoleExcluded,
        Disposition::UnsupportedLanguage,
        Disposition::Binary,
        Disposition::TooLarge,
        Disposition::BudgetExhausted,
        Disposition::ParseError,
        Disposition::Submodule,
        Disposition::Symlink,
        Disposition::ObjectUnavailable,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Disposition::Analysed => "analysed",
            Disposition::InventoryOnly => "inventory_only",
            Disposition::RoleExcluded => "role_excluded",
            Disposition::UnsupportedLanguage => "unsupported_language",
            Disposition::Binary => "binary",
            Disposition::TooLarge => "too_large",
            Disposition::BudgetExhausted => "budget_exhausted",
            Disposition::ParseError => "parse_error",
            Disposition::Submodule => "submodule",
            Disposition::Symlink => "symlink",
            Disposition::ObjectUnavailable => "object_unavailable",
        }
    }

    /// A gap is any path whose content analysis did not complete although it
    /// could have been expected to. `inventory_only` is not a gap: no content
    /// detector applies to that role. Everything else is.
    pub fn is_gap(self) -> bool {
        !matches!(self, Disposition::Analysed | Disposition::InventoryOnly)
    }
}

/// The machine-readable reason attached to a disposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    RoleNotAnalysed,
    RoleExcluded,
    NoLanguagePack,
    BinaryContent,
    FileOverLimit,
    TotalBytesBudget,
    NodeBudget,
    FactBudget,
    SyntaxErrorBase,
    SyntaxErrorHead,
    ManifestInvalid,
    SubmoduleNotFollowed,
    SymlinkNotFollowed,
    ObjectMissingBase,
    ObjectMissingHead,
}

impl Reason {
    pub const ALL: [Reason; 15] = [
        Reason::RoleNotAnalysed,
        Reason::RoleExcluded,
        Reason::NoLanguagePack,
        Reason::BinaryContent,
        Reason::FileOverLimit,
        Reason::TotalBytesBudget,
        Reason::NodeBudget,
        Reason::FactBudget,
        Reason::SyntaxErrorBase,
        Reason::SyntaxErrorHead,
        Reason::ManifestInvalid,
        Reason::SubmoduleNotFollowed,
        Reason::SymlinkNotFollowed,
        Reason::ObjectMissingBase,
        Reason::ObjectMissingHead,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Reason::RoleNotAnalysed => "role_not_analysed",
            Reason::RoleExcluded => "role_excluded",
            Reason::NoLanguagePack => "no_language_pack",
            Reason::BinaryContent => "binary_content",
            Reason::FileOverLimit => "file_over_limit",
            Reason::TotalBytesBudget => "total_bytes_budget",
            Reason::NodeBudget => "node_budget",
            Reason::FactBudget => "fact_budget",
            Reason::SyntaxErrorBase => "syntax_error_base",
            Reason::SyntaxErrorHead => "syntax_error_head",
            Reason::ManifestInvalid => "manifest_invalid",
            Reason::SubmoduleNotFollowed => "submodule_not_followed",
            Reason::SymlinkNotFollowed => "symlink_not_followed",
            Reason::ObjectMissingBase => "object_missing_base",
            Reason::ObjectMissingHead => "object_missing_head",
        }
    }
}
