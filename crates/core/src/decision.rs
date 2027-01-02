//! What an agent asked and the user answered. Transcripts hold both, but agents delete them
//! after a while, and with them the reasons why a project is the way it is.

use crate::briefing::redact;
use crate::session::clip;

/// Bytes of a question; what matters stands at its end.
const QUESTION: usize = 700;
const ANSWER: usize = 1200;
/// A question shorter than this rarely says what it is about.
const SHORT: usize = 90;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// Id of the agent that asked, and of the session.
    pub agent: String,
    pub session: String,
    /// Title of the session.
    pub topic: String,
    /// When it was answered, in seconds since 1970.
    pub at: i64,
    pub question: String,
    pub answer: String,
}

impl Decision {
    /// `None` if nothing was decided that is worth remembering. Known forms of keys are
    /// masked, as this is kept for long.
    pub fn new(question: &str, answer: &str, at: i64) -> Option<Self> {
        let (question, answer) = (question.trim(), answer.trim());
        if question.is_empty() || answer.is_empty() || is_routine(question, answer) {
            return None;
        }
        Some(Self {
            at,
            question: redact(question),
            answer: clip(&redact(answer), ANSWER),
            ..Self::default()
        })
    }
}

/// The question an answer of an agent ends with: its last paragraph, and the one before if
/// that is too short to be understood alone.
pub(crate) fn closing_question(reply: &str) -> Option<String> {
    let reply = reply.trim();
    if !reply.lines().last()?.contains('?') {
        return None;
    }
    let start = |text: &str| text.rfind("\n\n").map_or(0, |at| at + 2);
    let mut from = start(reply);
    if reply.len() - from < SHORT && from > 0 {
        from = start(reply[..from].trim_end());
    }
    Some(tail(&reply[from..], QUESTION))
}

/// At most `max` bytes from the end, cut between characters.
fn tail(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    format!("…{}", &text[text.ceil_char_boundary(text.len() - max)..])
}

/// "Shall I commit?" "Yes": says nothing about the project. A plain yes to anything else is
/// a decision, as the question says for what.
fn is_routine(question: &str, answer: &str) -> bool {
    const YES: [&str; 20] = [
        "yes", "y", "ok", "okay", "sure", "please", "go", "ahead", "do", "it", "ja", "j", "jo",
        "gerne", "gern", "bitte", "mach", "das", "passt", "klar",
    ];
    const CHORES: [&str; 9] = [
        "commit",
        "committe",
        "committen",
        "push",
        "pushe",
        "pushen",
        "pr",
        "weitermachen",
        "continue",
    ];
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        let words = words.filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    let last = question.lines().last().unwrap_or(question);
    words(answer)
        .iter()
        .all(|word| YES.contains(&word.as_str()))
        && words(last)
            .iter()
            .any(|word| CHORES.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_question_brings_the_paragraph_it_is_about() {
        let reply = "Long report.\n\nJSON is simple, SQLite can be searched.\n\nWhich one?";
        assert_eq!(
            closing_question(reply).unwrap(),
            "JSON is simple, SQLite can be searched.\n\nWhich one?"
        );
        let long = format!("Report.\n\n{} or not?", "word ".repeat(30));
        assert!(closing_question(&long).unwrap().starts_with("word"));
        assert_eq!(closing_question("Why? Because.\nDone."), None);
        assert_eq!(closing_question(""), None);
    }

    #[test]
    fn a_very_long_question_keeps_its_end() {
        let question = closing_question(&format!("{}?", "ü".repeat(2000))).unwrap();
        assert!(question.starts_with('…') && question.ends_with('?'));
        assert!(question.len() <= QUESTION + '…'.len_utf8());
    }

    #[test]
    fn chores_are_no_decisions_but_a_plain_yes_can_be_one() {
        let counts = |question, answer| Decision::new(question, answer, 1).is_some();
        assert!(!counts("Soll ich das committen?", "ja, bitte"));
        assert!(!counts("Shall I push and open a PR?", "Yes"));
        assert!(counts("Use SQLite instead of JSON?", "yes"));
        assert!(counts("Shall I commit?", "no, the format is still wrong"));
        assert!(!counts("Which one?", "  "));
    }

    #[test]
    fn keys_are_masked_on_both_sides() {
        let decision = Decision::new("Use sk-abcdefgh1?", "no, token=12345678", 1).unwrap();
        assert_eq!(decision.question, "Use sk-***?");
        assert_eq!(decision.answer, "no, token=***");
    }
}
