//! Unit tests for [`clank_core::transcript`].

test_r::enable!();

use clank_core::transcript::{Entry, Transcript};
use test_r::test;

#[test]
fn new_transcript_is_empty() {
    let t = Transcript::new();
    assert!(t.is_empty());
    assert_eq!(t.len(), 0);
}

#[test]
fn push_and_entries_round_trip() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput {
        text: "echo hello".into(),
    });
    t.push(Entry::CommandOutput {
        text: "hello\n".into(),
    });

    let entries: Vec<&Entry> = t.entries().collect();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].text(), "echo hello");
    assert_eq!(entries[1].text(), "hello\n");
}

#[test]
fn push_updates_len_and_is_empty() {
    let mut t = Transcript::new();
    assert!(t.is_empty());
    t.push(Entry::AiResponse {
        text: "response".into(),
    });
    assert!(!t.is_empty());
    assert_eq!(t.len(), 1);
}

#[test]
fn clear_removes_all_entries() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput { text: "a".into() });
    t.push(Entry::CommandInput { text: "b".into() });
    t.clear();
    assert!(t.is_empty());
    assert_eq!(t.len(), 0);
}

#[test]
fn trim_removes_from_front() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput {
        text: "first".into(),
    });
    t.push(Entry::CommandInput {
        text: "second".into(),
    });
    t.push(Entry::CommandInput {
        text: "third".into(),
    });

    t.trim(2);

    assert_eq!(t.len(), 1);
    assert_eq!(t.entries().next().unwrap().text(), "third");
}

#[test]
fn trim_zero_is_noop() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput { text: "a".into() });
    t.trim(0);
    assert_eq!(t.len(), 1);
}

#[test]
fn trim_all_clears_transcript() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput { text: "a".into() });
    t.push(Entry::CommandInput { text: "b".into() });
    t.trim(2);
    assert!(t.is_empty());
}

#[test]
#[should_panic(expected = "transcript::trim: n (5) exceeds transcript length (2)")]
fn trim_panics_when_n_exceeds_len() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput { text: "a".into() });
    t.push(Entry::CommandInput { text: "b".into() });
    t.trim(5);
}

#[test]
fn token_count_approx_zero_for_empty() {
    let t = Transcript::new();
    assert_eq!(t.token_count_approx(), 0);
}

#[test]
fn token_count_approx_nonzero_for_nonempty() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput {
        text: "echo hello world".into(),
    });
    assert!(t.token_count_approx() > 0);
}

#[test]
fn token_count_approx_accumulates_across_entries() {
    let mut t = Transcript::new();
    t.push(Entry::CommandInput {
        text: "echo hello".into(),
    });
    let single = t.token_count_approx();
    t.push(Entry::CommandOutput {
        text: "hello\n".into(),
    });
    assert!(t.token_count_approx() >= single);
}

#[test]
fn entry_text_returns_correct_text_for_all_variants() {
    let cases = [
        Entry::CommandInput { text: "cmd".into() },
        Entry::CommandOutput { text: "out".into() },
        Entry::AiResponse { text: "ai".into() },
        Entry::SummaryBlock { text: "sum".into() },
    ];
    let expected = ["cmd", "out", "ai", "sum"];
    for (entry, exp) in cases.iter().zip(expected.iter()) {
        assert_eq!(entry.text(), *exp);
    }
}
