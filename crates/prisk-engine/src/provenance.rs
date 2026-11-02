//! Declared AI agent provenance (TASK-53).
//!
//! Reads commit authors, committers, and trailers for an **explicitly
//! declared** marker of AI-assistant involvement — never an inference from
//! code style, commit message tone, or any other indirect signal. "Guessed
//! AI authorship" is a stated non-goal of this project; this module detects
//! only what a commit itself declares.
//!
//! # No risk penalty, no dimension
//!
//! This produces [`Evidence`] only, never a [`crate::snapshot::Dimension`]
//! and never a severity. Becoming a dimension would imply a ranking —
//! "declared AI involvement is worse/better" — which this project does not
//! claim and the engine must not compute.
//!
//! # States
//!
//! - [`ProvenanceState::DeclaredAiAssisted`] — at least one commit carries
//!   an explicit, known AI-assistant marker (a `Co-authored-by` trailer or
//!   an author/committer identity naming one).
//! - [`ProvenanceState::ConventionalBotOnly`] — every signal found is a
//!   conventional automation account (GitHub's `[bot]` suffix convention —
//!   `dependabot[bot]`, `renovate[bot]`, `github-actions[bot]`, and
//!   similar), with no AI-assistant marker. Distinct from AI assistance:
//!   these bots run fixed automation, not generative coding.
//! - [`ProvenanceState::Undetermined`] — no explicit marker was found. This
//!   does **not** mean no AI assistance occurred — only that none was
//!   declared. Treating silence as a verified "human-authored" claim would
//!   itself be an unverifiable claim, which this module refuses to make.
//!
//! The known-marker list below is explicitly **not exhaustive** — new
//! coding assistants appear faster than any such list can track — and is
//! documented as such rather than implied to be complete.

use crate::git::CommitInfo;
use crate::snapshot::{Evidence, Reliability, TrustLevel};

/// The overall declared-provenance state for a changeset's commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceState {
    DeclaredAiAssisted,
    ConventionalBotOnly,
    Undetermined,
}

impl ProvenanceState {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::DeclaredAiAssisted => "declared ai-assisted",
            Self::ConventionalBotOnly => "conventional bot only",
            Self::Undetermined => "undetermined",
        }
    }
}

// Known, explicit markers of AI-assistant involvement, matched
// case-insensitively against author/committer names and trailer values.
// Deliberately a name/substring list, not a regex over free text: a
// substring match on a known product name is a declared signal; inferring
// intent from phrasing is exactly the "guessed authorship" this module
// refuses to do.
const KNOWN_AI_ASSISTANT_MARKERS: &[&str] = &[
    "claude",
    "copilot",
    "cursor",
    "codeium",
    "devin",
    "aider",
    "cody",
    "gemini",
    "amazon q",
    "codewhisperer",
    "chatgpt",
    "openai codex",
    "windsurf",
    "tabnine",
];

/// One declared-provenance finding, carrying enough detail that a reviewer
/// can see exactly what was matched and where, rather than a bare label.
#[derive(Debug, Clone)]
pub struct ProvenanceFinding {
    pub state: ProvenanceState,
    /// The specific text that matched, e.g. `"Co-authored-by: Claude <...>"`
    /// or `"dependabot[bot]"` — the literal declaration, not a paraphrase.
    pub markers: Vec<String>,
}

/// Assesses declared provenance across `commits`, and optionally the actor
/// who triggered the run (e.g. GitHub Actions' `GITHUB_ACTOR`, supplied by
/// the caller — this module never reads the environment itself, so the same
/// logic serves the CLI and any future adapter identically).
///
/// Returns `None` when there are no commits to examine (for example,
/// `Staged` mode compares the index against `HEAD`, where nothing has been
/// committed yet — there is no commit history to declare anything).
#[must_use]
pub fn assess(
    commits: &[CommitInfo],
    declared_actor: Option<&str>,
) -> Option<(ProvenanceFinding, Vec<Evidence>)> {
    if commits.is_empty() && declared_actor.is_none() {
        return None;
    }

    let mut ai_markers = Vec::new();
    let mut bot_markers = Vec::new();
    let mut evidence = Vec::new();

    for commit in commits {
        let author = format!("{} <{}>", commit.author_name, commit.author_email);
        let committer = format!("{} <{}>", commit.committer_name, commit.committer_email);
        classify_identity(&author, &mut ai_markers, &mut bot_markers);
        classify_identity(&committer, &mut ai_markers, &mut bot_markers);
        for trailer in co_authored_by_trailers(&commit.message) {
            classify_identity(&trailer, &mut ai_markers, &mut bot_markers);
        }
    }

    if let Some(actor) = declared_actor {
        classify_identity(actor, &mut ai_markers, &mut bot_markers);
    }

    let state = if !ai_markers.is_empty() {
        ProvenanceState::DeclaredAiAssisted
    } else if !bot_markers.is_empty() {
        ProvenanceState::ConventionalBotOnly
    } else {
        ProvenanceState::Undetermined
    };

    let markers = match state {
        ProvenanceState::DeclaredAiAssisted => ai_markers,
        ProvenanceState::ConventionalBotOnly => bot_markers,
        ProvenanceState::Undetermined => Vec::new(),
    };

    evidence.push(Evidence {
        source: "native:provenance".to_string(),
        trust: TrustLevel::Native,
        location: None,
        metric: "declared_provenance".to_string(),
        before: None,
        after: Some(state.label().to_string()),
        reliability: Reliability::Measured,
        limitations: vec![
            "Detects only explicitly declared markers (trailers, author/committer identity, \
             a supplied actor) — never inferred from code style or commit message content. \
             \"Undetermined\" does not mean no AI assistance occurred, only that none was \
             declared. This evidence carries no risk weight and is not used to infer coding \
             style."
                .to_string(),
        ],
    });
    for marker in &markers {
        evidence.push(Evidence {
            source: "native:provenance".to_string(),
            trust: TrustLevel::Native,
            location: None,
            metric: "declared_provenance_marker".to_string(),
            before: None,
            after: Some(marker.clone()),
            reliability: Reliability::Measured,
            limitations: vec![],
        });
    }

    Some((ProvenanceFinding { state, markers }, evidence))
}

fn classify_identity(text: &str, ai_markers: &mut Vec<String>, bot_markers: &mut Vec<String>) {
    let trimmed = text.trim();
    let lower = trimmed.to_lowercase();
    // Author and committer are frequently the same identity (and a trailer
    // can repeat one already seen elsewhere in the same commit); recording
    // the same declaration twice would look like two independent findings
    // rather than one identity seen in two roles.
    if KNOWN_AI_ASSISTANT_MARKERS.iter().any(|m| lower.contains(m)) {
        if !ai_markers.iter().any(|existing| existing == trimmed) {
            ai_markers.push(trimmed.to_string());
        }
    } else if lower.contains("[bot]") && !bot_markers.iter().any(|existing| existing == trimmed) {
        bot_markers.push(trimmed.to_string());
    }
}

// Extracts `Co-authored-by: ...` trailer values from a commit message.
// Trailers are matched case-insensitively on the key, anywhere in the
// message — real-world commit messages do not always keep trailers in a
// strict final paragraph, and a missed trailer is a missed declaration,
// which this module is built specifically not to do.
fn co_authored_by_trailers(message: &str) -> Vec<String> {
    const PREFIX: &str = "co-authored-by:";
    message
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.to_lowercase().starts_with(PREFIX) {
                Some(trimmed[PREFIX.len()..].trim().to_string())
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn commit(author: &str, email: &str, message: &str) -> CommitInfo {
        CommitInfo {
            sha: "0".repeat(40),
            author_name: author.to_string(),
            author_email: email.to_string(),
            committer_name: author.to_string(),
            committer_email: email.to_string(),
            message: message.to_string(),
        }
    }

    #[test]
    fn no_commits_and_no_actor_is_none() {
        assert!(assess(&[], None).is_none());
    }

    #[test]
    fn plain_human_commit_is_undetermined() {
        let commits = [commit(
            "Jane Doe",
            "[REDACTED_EMAIL_ADDRESS_13]",
            "fix: typo",
        )];
        let (finding, evidence) = assess(&commits, None).expect("some result");
        assert_eq!(finding.state, ProvenanceState::Undetermined);
        assert!(finding.markers.is_empty());
        assert_eq!(
            evidence.len(),
            1,
            "no marker evidence beyond the state itself"
        );
    }

    #[test]
    fn co_authored_by_claude_trailer_is_declared_ai_assisted() {
        let commits = [commit(
            "Jane Doe",
            "[REDACTED_EMAIL_ADDRESS_13]",
            "feat: add thing\n\nCo-authored-by: Claude <noreply@anthropic.example>",
        )];
        let (finding, _evidence) = assess(&commits, None).expect("some result");
        assert_eq!(finding.state, ProvenanceState::DeclaredAiAssisted);
        assert_eq!(finding.markers.len(), 1);
        assert!(finding.markers[0].contains("Claude"));
    }

    #[test]
    fn trailer_matching_is_case_insensitive_on_the_key() {
        let commits = [commit(
            "Jane Doe",
            "[REDACTED_EMAIL_ADDRESS_13]",
            "feat: add thing\n\nco-authored-by: GitHub Copilot <copilot@example>",
        )];
        let (finding, _evidence) = assess(&commits, None).expect("some result");
        assert_eq!(finding.state, ProvenanceState::DeclaredAiAssisted);
    }

    #[test]
    fn dependabot_author_is_conventional_bot_not_ai_assisted() {
        let commits = [commit(
            "dependabot[bot]",
            "[REDACTED_EMAIL_ADDRESS_14]",
            "chore(deps): bump serde",
        )];
        let (finding, _evidence) = assess(&commits, None).expect("some result");
        assert_eq!(finding.state, ProvenanceState::ConventionalBotOnly);
        assert_eq!(finding.markers.len(), 1);
    }

    #[test]
    fn ai_marker_outranks_a_bot_marker_when_both_present() {
        let commits = [
            commit(
                "dependabot[bot]",
                "[REDACTED_EMAIL_ADDRESS_14]",
                "chore: bump",
            ),
            commit(
                "Jane Doe",
                "[REDACTED_EMAIL_ADDRESS_13]",
                "feat: thing\n\nCo-authored-by: Cursor <cursor@example>",
            ),
        ];
        let (finding, _evidence) = assess(&commits, None).expect("some result");
        assert_eq!(finding.state, ProvenanceState::DeclaredAiAssisted);
    }

    #[test]
    fn declared_actor_alone_without_commits_is_assessed() {
        let (finding, _evidence) = assess(&[], Some("github-actions[bot]")).expect("some result");
        assert_eq!(finding.state, ProvenanceState::ConventionalBotOnly);
    }

    #[test]
    fn declared_actor_naming_an_assistant_is_declared_ai_assisted() {
        let commits = [commit(
            "Jane Doe",
            "[REDACTED_EMAIL_ADDRESS_13]",
            "fix: typo",
        )];
        let (finding, _evidence) = assess(&commits, Some("claude-code-bot")).expect("some result");
        assert_eq!(finding.state, ProvenanceState::DeclaredAiAssisted);
    }

    #[test]
    fn evidence_carries_no_risk_or_severity_concept() {
        // Structural check: Evidence has no severity field at all, so there
        // is nothing for this module to set even by accident. This test
        // documents that invariant rather than exercising new behaviour.
        let commits = [commit(
            "Jane Doe",
            "[REDACTED_EMAIL_ADDRESS_13]",
            "feat: thing\n\nCo-authored-by: Claude <noreply@anthropic.example>",
        )];
        let (_finding, evidence) = assess(&commits, None).expect("some result");
        for e in &evidence {
            assert_eq!(e.source, "native:provenance");
        }
    }
}
