//! What is worth telling the user without being asked.
//!
//! Every fact is told once, by whichever Codepick sees it first. That is decided by a
//! [`Claim`], which only the first one gets. The rules are those of the GTK app.

use std::path::Path;

use crate::{Error, Facts, Memo, Project, Session, Settings, Summary};

const DAY: i64 = 86_400;
/// So long nothing may have happened: whoever is at work there needs no notice.
const QUIET: i64 = 600;
/// The same for an agent that asks for permission: it does nothing until then, and there is
/// no doubt that it asks.
pub const ASKED: i64 = 60;
/// More than this at once would only be noise. The others wait for the next look.
const MOST: usize = 3;
const MANY_COMMITS: usize = 5;
const MANY_LINES: u64 = 300;
/// A note this old may no longer be true.
const OLD: i64 = 7 * DAY;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An agent needs an answer.
    Waiting,
    /// Agents changed much that nobody has looked at.
    Review,
    /// There is a new summary the user has not seen.
    Summary,
    /// Much happened since the user noted something.
    Memo,
}

impl Kind {
    /// The more urgent one first.
    pub const ALL: [Self; 4] = [Self::Waiting, Self::Review, Self::Summary, Self::Memo];

    fn id(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Review => "review",
            Self::Summary => "brief",
            Self::Memo => "note",
        }
    }

    /// Seconds between two notices of this kind about one project.
    fn gap(self) -> i64 {
        match self {
            Self::Waiting | Self::Summary => 0,
            Self::Review => DAY,
            Self::Memo => 14 * DAY,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub project: Project,
    pub about: About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    Waiting(Box<Session>),
    Review {
        commits: usize,
        /// There are more.
        capped: bool,
        /// There is a summary, but something changed since.
        outdated: bool,
    },
    Summary {
        next: String,
    },
    Memo(Memo),
}

/// The right to tell a fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim<'a> {
    pub project: &'a Path,
    pub kind: &'static str,
    /// Another mark is another fact.
    pub mark: &'a str,
    /// Seconds since the last claim of this kind before there can be another one.
    pub gap: i64,
}

impl<'a> Claim<'a> {
    /// The user has seen this summary, so it is no news. `mark` is its [`Summary::at`].
    pub fn seen(summary: &'a Summary, mark: &'a str) -> Self {
        Self {
            project: &summary.path,
            kind: Kind::Summary.id(),
            mark,
            gap: 0,
        }
    }

    /// Granted at the first look only.
    fn since(project: &'a Path) -> Self {
        Self {
            project,
            kind: "since",
            mark: "1",
            gap: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    pub notices: Vec<Notice>,
    /// Codepick has never looked before.
    pub first: bool,
}

/// `claim` tells whether the claim was granted. If that cannot be stored, nothing more is
/// told: otherwise the same would be told again and again.
pub fn news(
    facts: &[Facts],
    settings: &Settings,
    now: i64,
    mut claim: impl FnMut(Claim) -> Result<bool, Error>,
) -> Result<News, Error> {
    let mut news = News {
        first: claim(Claim::since(Path::new("")))?,
        ..News::default()
    };
    for facts in facts {
        // The first look at a project only takes stock. Otherwise there would be a flood
        // when Codepick is new or finds a dozen projects at once.
        let first = claim(Claim::since(&facts.project.path))?;
        if !first && news.notices.len() == MOST {
            continue;
        }
        for kind in Kind::ALL {
            let Some((mark, about)) = due(facts, kind, now).filter(|_| settings.tells(kind)) else {
                continue;
            };
            let granted = claim(Claim {
                project: &facts.project.path,
                kind: kind.id(),
                mark: &mark,
                gap: kind.gap(),
            })?;
            // Two projects can share a folder and with it the session.
            let told = news.notices.iter().any(|other| {
                matches!((&other.about, &about), (About::Waiting(a), About::Waiting(b)) if a.id == b.id)
            });
            if granted && !first && !told {
                news.notices.push(Notice {
                    project: facts.project.clone(),
                    about,
                });
                break;
            }
        }
    }
    Ok(news)
}

/// The fact of this kind, if there is one, and its mark.
fn due(facts: &Facts, kind: Kind, now: i64) -> Option<(String, About)> {
    match kind {
        Kind::Waiting => {
            let session = facts.session.as_ref()?;
            let quiet = if session.permission { ASKED } else { QUIET };
            let lately = (quiet..DAY).contains(&(now - session.at));
            (session.waits(now) && lately).then(|| {
                let mark = format!("{}:{}", session.id, session.at);
                (mark, About::Waiting(Box::new(session.clone())))
            })
        }
        Kind::Review => {
            let state = facts.state.as_ref()?;
            let unseen = || state.recent.iter().filter(|commit| commit.by_agent);
            let commits = unseen().count();
            let lines: u64 = unseen().map(|commit| commit.added + commit.removed).sum();
            let lately = (QUIET..14 * DAY).contains(&(now - facts.active()));
            ((commits >= MANY_COMMITS || lines >= MANY_LINES) && lately).then(|| {
                let about = About::Review {
                    commits,
                    capped: state.capped,
                    outdated: facts.summary.is_some() && !facts.is_summarized(),
                };
                (state.head.clone(), about)
            })
        }
        Kind::Summary => {
            let summary = facts.summary.as_ref()?;
            (now - summary.at < DAY).then(|| {
                let next = summary.text.next.clone();
                (summary.at.to_string(), About::Summary { next })
            })
        }
        Kind::Memo => {
            let memo = Some(&facts.memo).filter(|memo| !memo.text.is_empty())?;
            let commits = facts.state.iter().flat_map(|state| &state.recent);
            let commits = commits.filter(|commit| commit.at > memo.at).count();
            let talked = facts.session.as_ref().map_or(0, |session| session.at);
            let changed = commits >= MANY_COMMITS || talked > memo.at + OLD;
            // Told again and again, but with the long gap of this kind.
            (now - memo.at >= OLD && changed)
                .then(|| ((now / DAY).to_string(), About::Memo(memo.clone())))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::git::{Commit, Status};
    use crate::memo::Progress;
    use crate::{Agent, Change, ProjectState, Section, project};

    static AGENT: Agent = Agent {
        id: "agent",
        name: "Agent",
        resume: &[],
    };
    const NOW: i64 = 100 * DAY;

    /// Grants claims like the real one does.
    #[derive(Default)]
    struct Told(HashMap<(String, &'static str), (String, i64)>);

    impl Told {
        fn look(&mut self, facts: &[Facts], settings: &Settings, now: i64) -> Vec<String> {
            let news = news(facts, settings, now, |claim| {
                let key = (claim.project.to_string_lossy().into_owned(), claim.kind);
                let before = self.0.get(&key);
                let granted =
                    before.is_none_or(|(mark, at)| mark != claim.mark && now - at >= claim.gap);
                if granted {
                    self.0.insert(key, (claim.mark.to_owned(), now));
                }
                Ok(granted)
            });
            let notices = news.unwrap().notices.into_iter();
            notices
                .map(|notice| {
                    let kind = match notice.about {
                        About::Waiting(_) => "waiting",
                        About::Review { .. } => "review",
                        About::Summary { .. } => "summary",
                        About::Memo(_) => "memo",
                    };
                    format!("{} {kind}", notice.project.name)
                })
                .collect()
        }

        /// What is told about projects that are known already.
        fn now(facts: &[Facts]) -> Vec<String> {
            let mut told = Self::default();
            let known: Vec<_> = facts
                .iter()
                .map(|facts| quiet(&facts.project.name))
                .collect();
            told.look(&known, &Settings::default(), NOW - DAY);
            told.look(facts, &Settings::default(), NOW)
        }
    }

    fn quiet(name: &str) -> Facts {
        Facts {
            project: Project {
                path: format!("/{name}").into(),
                name: name.to_owned(),
                editor: "code".to_owned(),
                own_opener: None,
                opener: None,
                kind: project::Kind::Folder,
                section: Section::Recent,
            },
            state: None,
            session: None,
            summary: None,
            memo: Memo::default(),
        }
    }

    fn waiting(name: &str, age: i64) -> Facts {
        let mut session = Session::new(&AGENT, name, NOW - age);
        session.question = true;
        Facts {
            session: Some(session),
            ..quiet(name)
        }
    }

    fn changed(name: &str, commits: usize, lines: u64, age: i64) -> Facts {
        let commit = Commit {
            sha: format!("{name}{commits}"),
            at: NOW - age,
            by_agent: true,
            added: lines,
            ..Commit::default()
        };
        let recent = vec![commit.clone(); commits];
        Facts {
            state: Some(ProjectState::assess(
                Status::default(),
                Some(commit),
                recent,
            )),
            ..quiet(name)
        }
    }

    #[test]
    fn a_question_counts_after_a_while_and_for_a_day() {
        for (age, told) in [
            (QUIET - 1, false),
            (QUIET, true),
            (DAY - 1, true),
            (DAY, false),
        ] {
            assert_eq!(Told::now(&[waiting("a", age)]).len() == 1, told, "{age}");
        }
        let mut answered = waiting("a", QUIET);
        answered.session.as_mut().unwrap().question = false;
        assert!(Told::now(&[answered]).is_empty());
    }

    #[test]
    fn a_request_for_permission_counts_sooner() {
        for (age, told) in [(ASKED - 1, false), (ASKED, true)] {
            let mut asks = waiting("a", age);
            let session = asks.session.as_mut().unwrap();
            (session.question, session.permission) = (false, true);
            assert_eq!(Told::now(&[asks]).len() == 1, told, "{age}");
        }
    }

    #[test]
    fn many_commits_or_many_lines_of_agents_count() {
        let count = |facts| Told::now(&[facts]).len();
        assert_eq!(count(changed("a", 5, 1, QUIET)), 1);
        assert_eq!(count(changed("a", 1, 300, QUIET)), 1);
        assert_eq!(count(changed("a", 4, 74, QUIET)), 0);
        assert_eq!(count(changed("a", 5, 1, QUIET - 1)), 0);
        assert_eq!(count(changed("a", 5, 1, 14 * DAY)), 0);
        let mut by_person = changed("a", 9, 900, QUIET);
        let state = by_person.state.as_mut().unwrap();
        state.recent.iter_mut().for_each(|c| c.by_agent = false);
        assert_eq!(count(by_person), 0);
    }

    #[test]
    fn a_new_summary_is_told_unless_it_was_seen() {
        let facts = |age| Facts {
            summary: Some(Summary {
                path: "/a".into(),
                at: NOW - age,
                ..Summary::default()
            }),
            ..quiet("a")
        };
        assert_eq!(Told::now(&[facts(DAY - 1)]), ["a summary"]);
        assert!(Told::now(&[facts(DAY)]).is_empty());
        let (mut told, settings) = (Told::default(), Settings::default());
        told.look(&[quiet("a")], &settings, NOW);
        let summary = facts(5).summary.unwrap();
        let mark = summary.at.to_string();
        let seen = Claim::seen(&summary, &mark);
        let key = (seen.project.to_string_lossy().into_owned(), seen.kind);
        told.0.insert(key, (mark.clone(), NOW));
        assert!(told.look(&[facts(5)], &settings, NOW).is_empty());
        assert_eq!(told.look(&[facts(4)], &settings, NOW), ["a summary"]);
    }

    #[test]
    fn an_old_note_is_doubted_if_much_happened_since() {
        let noted = |facts: Facts, age| Facts {
            memo: Memo::new("ask Anna", Progress::Unsaid, NOW - age),
            ..facts
        };
        let count = |facts| Told::now(&[facts]).len();
        // By hand, so that they are not also a reason for a review.
        let commits = |count| {
            let mut facts = changed("a", count, 1, DAY);
            let state = facts.state.as_mut().unwrap();
            state.recent.iter_mut().for_each(|c| c.by_agent = false);
            facts
        };
        assert_eq!(count(noted(commits(5), OLD)), 1);
        assert_eq!(count(noted(commits(5), OLD - 1)), 0);
        assert_eq!(count(noted(commits(4), OLD)), 0);
        assert_eq!(count(commits(5)), 0);
        let talked = || Facts {
            session: Some(Session::new(&AGENT, "a", NOW - DAY)),
            ..quiet("a")
        };
        assert_eq!(count(noted(talked(), 8 * DAY + 1)), 1);
        assert_eq!(count(noted(talked(), 8 * DAY)), 0);

        let (mut told, settings) = (Told::default(), Settings::default());
        told.look(&[quiet("a")], &settings, NOW);
        let facts = [noted(commits(5), OLD)];
        assert_eq!(told.look(&facts, &settings, NOW), ["a memo"]);
        assert!(told.look(&facts, &settings, NOW + 14 * DAY - 1).is_empty());
        assert_eq!(told.look(&facts, &settings, NOW + 14 * DAY), ["a memo"]);
    }

    #[test]
    fn the_first_look_only_takes_stock() {
        let (mut told, settings) = (Told::default(), Settings::default());
        let facts = [waiting("a", QUIET), changed("b", 5, 1, QUIET)];
        assert!(told.look(&facts, &settings, NOW).is_empty());
        assert!(told.look(&facts, &settings, NOW + 1).is_empty());
        // A new question is another fact.
        let next = [waiting("a", QUIET + 1)];
        assert_eq!(told.look(&next, &settings, NOW), ["a waiting"]);
        assert!(told.look(&next, &settings, NOW).is_empty());
    }

    #[test]
    fn changes_are_told_once_a_day() {
        let (mut told, settings) = (Told::default(), Settings::default());
        told.look(&[quiet("a")], &settings, NOW);
        let mut look = |commits, now| told.look(&[changed("a", commits, 1, QUIET)], &settings, now);
        assert_eq!(look(5, NOW), ["a review"]);
        assert!(look(6, NOW + DAY - 1).is_empty());
        assert_eq!(look(6, NOW + DAY), ["a review"]);
    }

    #[test]
    fn one_notice_for_each_project_and_three_at_once() {
        let both = Facts {
            state: changed("a", 5, 1, QUIET).state,
            ..waiting("a", QUIET)
        };
        assert_eq!(Told::now(&[both]), ["a waiting"]);
        let many = ["a", "b", "c", "d"].map(|name| waiting(name, QUIET));
        let mut told = Told::default();
        let settings = Settings::default();
        told.look(&["a", "b", "c", "d"].map(quiet), &settings, NOW);
        assert_eq!(told.look(&many, &settings, NOW).len(), 3);
        assert_eq!(told.look(&many, &settings, NOW), ["d waiting"]);
    }

    #[test]
    fn a_session_of_two_projects_is_told_once() {
        let mut other = waiting("b", QUIET);
        other.session = waiting("a", QUIET).session;
        assert_eq!(Told::now(&[waiting("a", QUIET), other]), ["a waiting"]);
    }

    #[test]
    fn the_user_decides_what_is_told() {
        let facts = [waiting("a", QUIET), changed("b", 5, 1, QUIET)];
        let told = |changes: &[Change]| {
            let mut settings = Settings::default();
            for change in changes {
                settings.apply(change);
            }
            let mut told = Told::default();
            told.look(&[quiet("a"), quiet("b")], &settings, NOW);
            told.look(&facts, &settings, NOW)
        };
        let off = |kind| Change::NotifyAbout { kind, on: false };
        assert_eq!(told(&[]), ["a waiting", "b review"]);
        assert_eq!(told(&[off(Kind::Waiting)]), ["b review"]);
        assert_eq!(told(&[off(Kind::Review)]), ["a waiting"]);
        assert!(told(&[Change::Notify(false)]).is_empty());
    }

    #[test]
    fn what_cannot_be_stored_is_not_told() {
        let failed = news(&[waiting("a", QUIET)], &Settings::default(), NOW, |_| {
            Err(Error::NotesNotSaved {
                reason: "locked".to_owned(),
            })
        });
        assert_eq!(failed.unwrap_err().code(), "notes_not_saved");
    }
}
