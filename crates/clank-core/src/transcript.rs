//! Transcript data structure for clank.sh.
//!
//! The transcript is the shell's sliding-window record of everything rendered
//! to the terminal in the current session: every command typed, every output
//! produced, and every AI response. It is a first-class value owned by the
//! shell, not a side-effect of the terminal emulator.
//!
//! # Examples
//!
//! ```rust
//! use clank_core::transcript::{Entry, Transcript};
//!
//! let mut t = Transcript::new();
//! assert!(t.is_empty());
//!
//! t.push(Entry::CommandInput { text: "echo hello".into() });
//! t.push(Entry::CommandOutput { text: "hello\n".into() });
//! assert_eq!(t.len(), 2);
//!
//! // Trim the oldest entry.
//! t.trim(1);
//! assert_eq!(t.len(), 1);
//!
//! // Clear all entries.
//! t.clear();
//! assert!(t.is_empty());
//! ```

use std::collections::VecDeque;

/// A single entry in the shell transcript.
#[derive(Debug, Clone)]
pub enum Entry {
    /// A command line typed by the user.
    CommandInput {
        /// The raw command text as typed, without a trailing newline.
        text: String,
    },
    /// The output produced by a command.
    ///
    /// At this stage the body may be empty; full output capture is deferred
    /// until the process model exposes per-command output interception.
    CommandOutput {
        /// The command's stdout + stderr, combined.
        text: String,
    },
    /// A response from an AI model.
    AiResponse {
        /// The model's response text.
        text: String,
    },
    /// A summary block produced by transcript compaction.
    ///
    /// Replaces the leading portion of the transcript when the token budget
    /// is approached. The boundary between summarised and live history is
    /// always explicit.
    SummaryBlock {
        /// The summary text.
        text: String,
    },
}

impl Entry {
    /// Return the text content of this entry.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::CommandInput { text }
            | Self::CommandOutput { text }
            | Self::AiResponse { text }
            | Self::SummaryBlock { text } => text,
        }
    }

    /// Return a short human-readable label for the entry type.
    #[must_use]
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::CommandInput { .. } => "input",
            Self::CommandOutput { .. } => "output",
            Self::AiResponse { .. } => "ai-response",
            Self::SummaryBlock { .. } => "summary",
        }
    }

    /// Approximate token count for this entry (4 chars ≈ 1 token).
    ///
    /// This is a rough estimate used for budget tracking. It will be replaced
    /// by a proper tokenizer when one is integrated.
    fn token_count_approx(&self) -> usize {
        self.text().chars().count().saturating_add(3) / 4
    }
}

/// The shell's session transcript.
///
/// A sliding window of [`Entry`] values recording all commands typed, output
/// produced, AI responses, and summary blocks for the current session.
///
/// # Sliding-window semantics
///
/// Entries accumulate via [`push`](Self::push). The oldest entries can be
/// removed with [`trim`](Self::trim) or all entries discarded with
/// [`clear`](Self::clear). [`token_count_approx`](Self::token_count_approx)
/// gives a rough estimate of the total token budget consumed.
#[derive(Debug, Default)]
pub struct Transcript {
    /// `VecDeque` gives O(1) push-back and O(1) pop-front for trim.
    entries: VecDeque<Entry>,
}

impl Transcript {
    /// Create an empty transcript.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }

    /// Append an entry to the transcript.
    pub fn push(&mut self, entry: Entry) {
        self.entries.push_back(entry);
    }

    /// Iterate over all entries in chronological order.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Remove all entries from the transcript.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Remove the oldest `n` entries from the transcript.
    ///
    /// # Panics
    ///
    /// Panics if `n > self.len()`. Callers must guard against this.
    pub fn trim(&mut self, n: usize) {
        assert!(
            n <= self.entries.len(),
            "transcript::trim: n ({n}) exceeds transcript length ({})",
            self.entries.len()
        );
        self.entries.drain(..n);
    }

    /// Return the number of entries in the transcript.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return `true` if the transcript contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Approximate total token count across all entries.
    ///
    /// Uses a naive 4-chars-per-token estimate. This will be replaced by a
    /// proper tokenizer when one is integrated.
    #[must_use]
    pub fn token_count_approx(&self) -> usize {
        self.entries.iter().map(Entry::token_count_approx).sum()
    }

    /// Replace the oldest `n` entries with a pre-computed summary block.
    ///
    /// This is the compaction primitive. The caller is responsible for
    /// generating the summary text (e.g. via `ask`).
    ///
    /// # Panics
    ///
    /// Panics if `n > self.len()`. Callers must guard against this.
    pub fn compact(&mut self, n: usize, summary: String) {
        self.trim(n);
        self.entries
            .push_front(Entry::SummaryBlock { text: summary });
    }
}
