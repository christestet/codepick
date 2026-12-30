//! The status for people: one line for each project, in the order of the window and in the
//! user's language. Scripts take the JSON; this may change with every version.

use codepick_core::Preferences;

use crate::status::{Git, Project, Status};

/// Longer names are cut off.
const NAME: usize = 32;

/// How something is drawn, as codes of the terminal.
const BOLD: &str = "1";
const DIM: &str = "2";
const WAITS: &str = "33";
const REVIEW: &str = "36";

/// The words are those of the window (`crates/desktop/src/wording`).
struct Texts {
    code: &'static str,
    projects: [&'static str; 2],
    wait: [&'static str; 2],
    to_review: &'static str,
    none: &'static str,
    asks_permission: &'static str,
    waits: &'static str,
    more_than: &'static str,
    unseen: [&'static str; 2],
    dirty: [&'static str; 2],
    ahead: [&'static str; 2],
    committed: &'static str,
    just_now: &'static str,
    ago: fn(&str) -> String,
    minutes: [&'static str; 2],
    hours: [&'static str; 2],
    days: [&'static str; 2],
}

/// The first one is for all who speak none of them.
static LANGUAGES: [Texts; 2] = [
    Texts {
        code: "en",
        projects: ["project", "projects"],
        wait: ["waits for you", "wait for you"],
        to_review: "to review",
        none: "No projects yet. Open Codepick, it looks for them.",
        asks_permission: "asks for permission",
        waits: "waits for an answer",
        more_than: "more than",
        unseen: ["new agent commit", "new agent commits"],
        dirty: ["uncommitted change", "uncommitted changes"],
        ahead: ["commit not pushed", "commits not pushed"],
        committed: "everything committed",
        just_now: "just now",
        ago: |time| format!("{time} ago"),
        minutes: ["minute", "minutes"],
        hours: ["hour", "hours"],
        days: ["day", "days"],
    },
    Texts {
        code: "de",
        projects: ["Projekt", "Projekte"],
        wait: ["wartet auf dich", "warten auf dich"],
        to_review: "zu prüfen",
        none: "Noch keine Projekte. Öffne Codepick, es sucht danach.",
        asks_permission: "bittet um Freigabe",
        waits: "wartet auf Antwort",
        more_than: "mehr als",
        unseen: ["neuer Agenten-Commit", "neue Agenten-Commits"],
        dirty: ["offene Änderung", "offene Änderungen"],
        ahead: ["Commit nicht gepusht", "Commits nicht gepusht"],
        committed: "alles committet",
        just_now: "gerade eben",
        ago: |time| format!("vor {time}"),
        minutes: ["Minute", "Minuten"],
        hours: ["Stunde", "Stunden"],
        days: ["Tag", "Tagen"],
    },
];

/// The language the user chose, else the first of the system's that there is.
pub fn language(preferences: &dyn Preferences) -> String {
    let chosen = preferences.settings().language;
    let wanted = chosen.into_iter().chain(preferences.languages());
    let mut known = wanted.filter_map(|wanted| texts(&wanted).map(|texts| texts.code));
    known.next().unwrap_or(LANGUAGES[0].code).to_owned()
}

/// `de-AT` and `de_AT` are `de`.
fn texts(language: &str) -> Option<&'static Texts> {
    let code = language.split(['-', '_']).next()?;
    LANGUAGES
        .iter()
        .find(|texts| texts.code.eq_ignore_ascii_case(code))
}

pub fn draw(status: &Status, language: &str, colors: bool) -> String {
    let texts = texts(language).unwrap_or(&LANGUAGES[0]);
    if status.projects.is_empty() {
        return texts.none.to_owned();
    }
    let paint = |code: &str, text: &str| {
        if colors {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    };
    let mut title = vec![paint(BOLD, &counted(status.projects.len(), texts.projects))];
    if status.waiting > 0 {
        title.push(paint(WAITS, &counted(status.waiting, texts.wait)));
    }
    if status.review > 0 {
        let review = format!("{} {}", status.review, texts.to_review);
        title.push(paint(REVIEW, &review));
    }
    let rows = status.projects.iter().map(|project| {
        let time = match project.active {
            0 => String::new(),
            at => ago(status.at - at, texts),
        };
        (project, shown_name(&project.name), time)
    });
    let rows: Vec<_> = rows.collect();
    let widest = |width: fn(&(&Project, String, String)) -> usize| rows.iter().map(width).max();
    let names = widest(|(_, name, _)| name.chars().count()).unwrap_or(0);
    let times = widest(|(_, _, time)| time.chars().count()).unwrap_or(0);
    let mut lines = vec![title.join(" · "), String::new()];
    for (project, name, time) in &rows {
        let review = project.git.as_ref().is_some_and(|git| git.unseen > 0);
        let mark = match (&project.waits, review) {
            (Some(_), _) => paint(WAITS, "●"),
            (None, true) => paint(REVIEW, "●"),
            (None, false) => " ".to_owned(),
        };
        let mut facts = Vec::new();
        if let Some(waits) = &project.waits {
            let what = if waits.what == "permission" {
                texts.asks_permission
            } else {
                texts.waits
            };
            facts.push(paint(WAITS, &format!("{} {what}", waits.name)));
        }
        if let Some(git) = &project.git {
            facts.extend(git_facts(git, texts, &paint));
        }
        let name = paint(BOLD, &format!("{name:names$}"));
        let time = paint(DIM, &format!("{time:times$}"));
        let line = format!("{mark} {name}  {time}  {}", facts.join(" · "));
        lines.push(line.trim_end().to_owned());
    }
    lines.join("\n")
}

fn git_facts(git: &Git, texts: &Texts, paint: &dyn Fn(&str, &str) -> String) -> Vec<String> {
    let mut facts = Vec::new();
    if !git.branch.is_empty() {
        facts.push(paint(DIM, &harmless(&git.branch)));
    }
    if git.unseen > 0 {
        let commits = counted(git.unseen as usize, texts.unseen);
        let commits = if git.more {
            format!("{} {commits}", texts.more_than)
        } else {
            commits
        };
        facts.push(paint(REVIEW, &commits));
    }
    if git.dirty > 0 {
        facts.push(counted(git.dirty as usize, texts.dirty));
    }
    if git.ahead > 0 {
        facts.push(counted(git.ahead as usize, texts.ahead));
    }
    if git.level == "clean" {
        facts.push(paint(DIM, texts.committed));
    }
    facts
}

fn shown_name(name: &str) -> String {
    let name = harmless(name);
    if name.chars().count() <= NAME {
        return name;
    }
    name.chars().take(NAME - 1).chain(['…']).collect()
}

/// The name of a folder may hold anything, also codes that change the terminal.
fn harmless(text: &str) -> String {
    text.replace(char::is_control, "�")
}

fn counted(count: usize, [one, many]: [&str; 2]) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// With the same steps as in the window.
fn ago(seconds: i64, texts: &Texts) -> String {
    let (count, unit) = match seconds.max(0) {
        0..90 => return texts.just_now.to_owned(),
        s @ 90..5400 => ((s + 30) / 60, texts.minutes),
        s @ 5400..129_600 => ((s + 1800) / 3600, texts.hours),
        s => ((s + 43_200) / 86_400, texts.days),
    };
    (texts.ago)(&counted(count as usize, unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::Waits;

    fn status() -> Status {
        let git = |level, unseen, dirty| Git {
            level,
            branch: "main".to_owned(),
            dirty,
            ahead: 0,
            unseen,
            more: false,
        };
        let project = |name: &str, active, waits, git| Project {
            name: name.to_owned(),
            path: format!("/{name}"),
            pinned: false,
            active,
            waits,
            git,
        };
        let waits = Waits {
            agent: "claude",
            name: "Claude Code",
            what: "permission",
            since: 9_990,
        };
        Status {
            version: 1,
            at: 10_000,
            waiting: 1,
            review: 1,
            projects: vec![
                project("atlas", 9_990, Some(waits), Some(git("dirty", 0, 2))),
                project("signal", 2_800, None, Some(git("review", 1, 0))),
                project("a\x1b[2Jb", 0, None, None),
            ],
            problems: Vec::new(),
        }
    }

    #[test]
    fn each_project_has_one_line_in_columns() {
        let expected = "\
3 Projekte · 1 wartet auf dich · 1 zu prüfen

● atlas   gerade eben    Claude Code bittet um Freigabe · main · 2 offene Änderungen
● signal  vor 2 Stunden  main · 1 neuer Agenten-Commit
  a�[2Jb";
        assert_eq!(draw(&status(), "de-AT", false), expected);
        assert!(draw(&status(), "fr", false).starts_with("3 projects · 1 waits for you"));
    }

    #[test]
    fn colors_add_nothing_else() {
        let mut plain = draw(&status(), "en", true);
        for code in [BOLD, DIM, WAITS, REVIEW, "0"] {
            plain = plain.replace(&format!("\x1b[{code}m"), "");
        }
        let lines = |text: &str| text.lines().map(|l| l.trim_end().to_owned()).collect();
        let (plain, expected): (Vec<_>, Vec<_>) =
            (lines(&plain), lines(&draw(&status(), "en", false)));
        assert_eq!(plain, expected);
    }
}
