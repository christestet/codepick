//! Ranking, the same rules as `src/codepick.blood`.

use unicode_normalization::UnicodeNormalization;

/// One searchable entry. Text is folded once, not on every key press.
#[derive(Clone, Debug, Default)]
pub struct Candidate {
    title: String,
    context: String,
    pinned: bool,
}

impl Candidate {
    /// `context` is everything else worth finding: path, editor, state.
    pub fn new(title: &str, context: &str, pinned: bool) -> Self {
        Self {
            title: fold(title),
            context: fold(context),
            pinned,
        }
    }
}

/// Indices of the matches, best first; equal scores keep their order.
pub fn search<'a>(candidates: impl IntoIterator<Item = &'a Candidate>, query: &str) -> Vec<usize> {
    let query = fold(query);
    let mut hits: Vec<(u32, usize)> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, candidate)| Some((score(candidate, &query)?, index)))
        .collect();
    hits.sort_by_key(|&(score, index)| (std::cmp::Reverse(score), index));
    hits.into_iter().map(|(_, index)| index).collect()
}

/// Ignores case and how accents are encoded.
fn fold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss").nfc().collect()
}

/// `None` if any word of the query is not found.
fn score(candidate: &Candidate, query: &str) -> Option<u32> {
    let title = candidate.title.as_str();
    query
        .split_whitespace()
        .try_fold(if candidate.pinned { 20 } else { 1 }, |points, word| {
            Some(
                points
                    + if title == word {
                        500
                    } else if title.starts_with(word) {
                        250
                    } else if title.contains(word) {
                        120
                    } else if candidate.context.contains(word) {
                        50
                    } else {
                        25 - gaps(title, word)?.min(24)
                    },
            )
        })
}

/// Characters skipped when `word` is read as scattered letters of `title`.
fn gaps(title: &str, word: &str) -> Option<u32> {
    let mut letters = title.chars();
    let mut skipped = 0;
    for wanted in word.chars() {
        skipped += letters.by_ref().position(|letter| letter == wanted)? as u32;
    }
    Some(skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(title: &str, context: &str, query: &str, pinned: bool) -> Option<u32> {
        score(&Candidate::new(title, context, pinned), &fold(query))
    }

    #[test]
    fn ranks_like_the_blood_core() {
        assert!(points("code", "", "code", false) > points("codec", "", "code", true));
        assert!(points("bücher", "/work", "work büh", false).is_some());
        assert_eq!(points("demo", "", "z", true), None);
        assert!(points("demo", "", "", true) > points("app", "", "", false));
    }

    #[test]
    fn folds_case_and_accents() {
        assert_eq!(points("Bücher", "", "BU\u{308}CHER", false), Some(501));
        assert_eq!(points("Straße", "", "STRASSE", false), Some(501));
    }

    #[test]
    fn equal_scores_keep_their_order() {
        let list = ["a1", "b", "a2"].map(|title| Candidate::new(title, "", false));
        assert_eq!(search(&list, ""), [0, 1, 2]);
        assert_eq!(search(&list, "a"), [0, 2]);
    }
}
