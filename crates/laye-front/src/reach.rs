//! 「[Fable 5.2] Who reaches what at laye: its Tablet of Reach, and the one place that reads it.」

// "can't laye have like a normal API ?"
// "like what QNTX does"
// "and just follow that model"
// "everything is solved already before and well;"
// "just give laye it's own tablet"
//
// 「[Fable 5.2] The model is QNTX's server/reach. The tablet is compiled in, written in the notation」
// 「[Fable 5.2] QNTX's is written in. A line that does not read is an error and no skipped line. A path」
// 「[Fable 5.2] no line names is ROOT's and nobody else's.」
//
// "but the tablet would be per deployer, not something we decide for everyone here"
// "It should be private, owned by the node's deployment repository"
//
// 「[Fable 5.2] The tablet compiled in is the deployment's: its repository builds laye with its own」
// 「[Fable 5.2] where laye's stands (flake.nix, withTablet). laye's own is for its tests and development.」

use std::collections::{BTreeMap, BTreeSet};

use laye_said::governance::say;

/// 「[Fable 5.2] What every line of the tablet is about.」
const SUBJECT: &str = "REACH";

/// 「[Fable 5.2] No level anybody holds: the path is answered without asking who is calling.」
pub const ANYONE: &str = "ANYONE";
/// 「[Fable 5.2] ROOT reaches everything, named on a line or not.」
pub const ROOT: &str = "ROOT";
/// 「[Fable 5.2] Somebody a root invited (QNTX's USER).」
pub const USER: &str = "USER";

// "FOR ANY OF ALICE'S AGENT TO READ ROBERT,"
/// 「[Opus 5.6] A session's own key, once a person's key let it in (/auth/admit).」
pub const AGENT: &str = "AGENT";

/// 「[Fable 5.2] Every level a line may name. Anything else is a typo, and a typo that read would」
/// 「[Fable 5.2] widen or narrow a path without anybody deciding it.」
pub const LEVELS: [&str; 4] = [ANYONE, ROOT, USER, AGENT];
/// 「[Opus 5.6] What somebody can be granted. ANYONE is held by nobody, and who is ROOT is not a line's to say.」
const GRANTED: [&str; 2] = [USER, AGENT];

/// 「[Fable 5.2] The tablet this laye was built with.」
pub static TABLET: &str = include_str!("../tablet-of-reach");

/// 「[Fable 5.2] What one line says of one path.」
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// 「[Fable 5.2] Answered without asking who is calling.」
    pub anyone: bool,
    /// 「[Fable 5.2] The levels as the line wrote them, ROOT and ANYONE included.」
    pub named: Vec<String>,
}

impl Row {
    /// 「[Fable 5.2] Whether somebody at `level` reaches the path; `None` is nobody in particular.」
    pub fn admits(&self, level: Option<&str>) -> bool {
        self.anyone
            || level == Some(ROOT)
            || level.is_some_and(|held| self.named.iter().any(|named| named == held))
    }
}

/// 「[Fable 5.2] The tablet, read: each path it names and what is said of it.」
#[derive(Debug, Default)]
pub struct Tablet {
    rows: BTreeMap<String, Row>,
    /// 「[Opus 5.6] Who may grant a level, by the level: what its lines name after `by`.」
    by: BTreeMap<String, BTreeSet<String>>,
}

/// 「[Fable 5.2] The tablet this laye was built with, read. A tablet that does not read serves」
/// 「[Fable 5.2] nothing: whoever starts laye is told the line.」
pub fn tablet() -> Result<Tablet, String> {
    read(TABLET)
}

/// 「[Fable 5.2] A tablet read from its text: `REACH is '<path>' '<path>' of LEVEL LEVEL by LEVEL`, a line each.」
pub fn read(text: &str) -> Result<Tablet, String> {
    let mut rows = BTreeMap::new();
    let mut by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(first) = fields.next() else { continue };
        if first.starts_with('#') {
            continue;
        }
        if first != SUBJECT || fields.next() != Some("is") {
            return Err(say("a-line-of-the-tablet-is-about-reach", &[("line", line)]));
        }
        let said: Vec<&str> = fields.collect();
        let mut sides = said.splitn(2, |field| *field == "of");
        let paths = sides.next().unwrap_or_default();
        let mut sides = sides.next().unwrap_or_default().splitn(2, |field| *field == "by");
        let levels = sides.next().unwrap_or_default();
        let granters = sides.next();
        if paths.is_empty() {
            return Err(say("a-line-of-the-tablet-names-no-path", &[("line", line)]));
        }
        if levels.is_empty() {
            return Err(say("a-line-of-the-tablet-names-no-level", &[("line", line)]));
        }
        for level in levels.iter().chain(granters.unwrap_or_default()) {
            if !LEVELS.contains(level) {
                return Err(say(
                    "a-line-of-the-tablet-names-what-is-no-level",
                    &[("line", line), ("level", level)],
                ));
            }
        }
        if let Some(granters) = granters {
            let granted: Vec<&&str> = levels.iter().filter(|level| GRANTED.contains(level)).collect();
            if granted.is_empty() {
                return Err(say("a-line-of-the-tablet-grants-nothing", &[("line", line)]));
            }
            if granters.is_empty() || granters.contains(&ANYONE) {
                return Err(say("a-line-of-the-tablet-names-nobody-after-by", &[("line", line)]));
            }
            for level in granted {
                by.entry(level.to_string())
                    .or_default()
                    .extend(granters.iter().map(|granter| granter.to_string()));
            }
        }
        let row = Row {
            anyone: levels.contains(&ANYONE),
            named: levels.iter().map(|level| level.to_string()).collect(),
        };
        for quoted in paths {
            let path = quoted
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
                .filter(|path| !path.is_empty())
                .ok_or_else(|| {
                    say("a-path-of-the-tablet-is-quoted", &[("line", line), ("path", quoted)])
                })?;
            if rows.insert(path.to_string(), row.clone()).is_some() {
                return Err(say("a-path-is-in-the-tablet-twice", &[("path", path)]));
            }
        }
    }
    Ok(Tablet { rows, by })
}

impl Tablet {
    /// 「[Fable 5.2] Every path the tablet names. A caller learns its paths and not its grants.」
    pub fn paths(&self) -> Vec<&str> {
        self.rows
            .keys()
            .filter(|named| named.starts_with('/'))
            .map(String::as_str)
            .collect()
    }

    /// 「[Opus 5.6] Whether somebody at `level` may grant `granted`: ROOT may, and who a line names after」
    /// 「[Opus 5.6] `by`. A level no line names after `by` is ROOT's alone to grant (QNTX ADR-034).」
    pub fn may_grant(&self, level: Option<&str>, granted: &str) -> bool {
        level == Some(ROOT)
            || level.is_some_and(|held| self.by.get(granted).is_some_and(|by| by.contains(held)))
    }

    /// 「[Fable 5.2] Every path the tablet names, with what its line says of it.」
    pub fn lines(&self) -> impl Iterator<Item = (&str, &Row)> {
        self.rows
            .iter()
            .filter(|(named, _)| named.starts_with('/'))
            .map(|(named, row)| (named.as_str(), row))
    }

    /// 「[Fable 5.2] What the tablet says of the path a request asks: the line's own path and its row.」
    /// 「[Fable 5.2] The most particular line wins, as on QNTX's mux: a path as written, before one」
    /// 「[Fable 5.2] that names a segment in braces, before one that ends in a slash and holds all」
    /// 「[Fable 5.2] under it; among those, the longer. `None` is a path no line names.」
    pub fn of(&self, asked: &str) -> Option<(&str, &Row)> {
        self.rows
            .iter()
            .filter(|(named, _)| named.starts_with('/'))
            .filter_map(|(named, row)| Some((particular(named, asked)?, named.as_str(), row)))
            .max_by_key(|(how, _, _)| *how)
            .map(|(_, named, row)| (named, row))
    }
}

/// 「[Fable 5.2] How particular a line's path is about what was asked, when it holds it at all:」
/// 「[Fable 5.2] the segments it writes out, the segments it names, and whether it ends where the」
/// 「[Fable 5.2] asked path ends.」
fn particular(named: &str, asked: &str) -> Option<(usize, usize, bool)> {
    let under = named.ends_with('/');
    let wants: Vec<&str> = named.trim_end_matches('/').split('/').skip(1).collect();
    let wants: &[&str] = if named == "/" { &[] } else { &wants };
    let got: Vec<&str> = asked.split('/').skip(1).collect();
    if got.len() < wants.len() || (!under && got.len() != wants.len()) {
        return None;
    }
    let mut written = 0;
    for (want, got) in wants.iter().zip(&got) {
        if want.starts_with('{') && want.ends_with('}') {
            if got.is_empty() {
                return None;
            }
        } else if want == got {
            written += 1;
        } else {
            return None;
        }
    }
    Some((written, wants.len(), !under))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_of<'a>(read: &'a Tablet, asked: &str) -> Option<&'a str> {
        read.of(asked).map(|(named, _)| named)
    }

    fn admits(read: &Tablet, asked: &str, level: Option<&str>) -> bool {
        read.of(asked).is_some_and(|(_, row)| row.admits(level))
    }

    #[test]
    fn a_line_says_who_reaches_each_path_it_names() {
        let read = read(
            "# a comment\n\nREACH is '/laye/a' '/laye/b'   of ROOT USER\nREACH is '/laye/c' of ANYONE\n",
        );
        assert_eq!(read.as_ref().err(), None);
        let read = read.unwrap_or_default();
        assert_eq!(read.paths(), ["/laye/a", "/laye/b", "/laye/c"]);
        assert!(admits(&read, "/laye/a", Some(ROOT)));
        assert!(admits(&read, "/laye/a", Some(USER)));
        assert!(!admits(&read, "/laye/a", None));
        assert!(admits(&read, "/laye/c", None));
    }

    #[test]
    fn root_reaches_a_path_whose_line_does_not_name_root() {
        let read = read("REACH is '/laye/a' of USER\n").unwrap_or_default();
        assert!(admits(&read, "/laye/a", Some(ROOT)));
    }

    #[test]
    fn a_path_no_line_names_is_none() {
        let read = read("REACH is '/laye/a' of ANYONE\n").unwrap_or_default();
        assert_eq!(line_of(&read, "/laye/a"), Some("/laye/a"));
        assert_eq!(line_of(&read, "/laye/b"), None);
        assert_eq!(line_of(&read, "/laye/a/more"), None);
        assert_eq!(line_of(&read, "/laye"), None);
    }

    #[test]
    fn the_most_particular_line_wins() {
        let read = read(
            "REACH is '/' of ANYONE\nREACH is '/laye/' of USER\nREACH is '/laye/{name}' of ROOT\nREACH is '/laye/me' of ANYONE\n",
        )
        .unwrap_or_default();
        assert_eq!(line_of(&read, "/laye/me"), Some("/laye/me"));
        assert_eq!(line_of(&read, "/laye/you"), Some("/laye/{name}"));
        assert_eq!(line_of(&read, "/laye/you/and/more"), Some("/laye/"));
        assert_eq!(line_of(&read, "/laye/"), Some("/laye/"));
        assert_eq!(line_of(&read, "/elsewhere"), Some("/"));
        assert_eq!(line_of(&read, "/"), Some("/"));
    }

    // 「[Opus 5.6] The next four are QNTX's server/auth/by_test.go, at laye's levels.」
    #[test]
    fn who_a_line_names_after_by_grants_the_level_it_names() {
        let read = read("REACH is '/laye/a' of AGENT by ROOT USER\n").unwrap_or_default();
        assert!(read.may_grant(Some(USER), AGENT));
        assert!(admits(&read, "/laye/a", Some(AGENT)));
        assert!(!admits(&read, "/laye/a", Some(USER)), "by says who grants, and not who reaches");
    }

    #[test]
    fn who_no_line_names_after_by_does_not_grant() {
        let read = read("REACH is '/laye/a' of AGENT by USER\n").unwrap_or_default();
        assert!(!read.may_grant(Some(AGENT), AGENT));
        assert!(!read.may_grant(None, AGENT));
        assert!(!read.may_grant(Some(USER), USER), "by on a line of AGENT says nothing of USER");
    }

    #[test]
    fn a_level_nobody_is_named_for_is_roots_alone_to_grant() {
        let read = read("REACH is '/laye/a' of ROOT USER\n").unwrap_or_default();
        assert!(read.may_grant(Some(ROOT), USER));
        assert!(!read.may_grant(Some(USER), USER));
    }

    #[test]
    fn root_grants_whether_a_line_names_it_or_not() {
        let read = read("REACH is '/laye/a' of ROOT USER by USER\n").unwrap_or_default();
        assert!(read.may_grant(Some(ROOT), USER));
        assert!(read.may_grant(Some(USER), USER));
        assert!(!read.may_grant(Some(USER), ROOT), "who is ROOT is not a line's to say");
    }

    #[test]
    fn a_level_is_granted_by_whoever_any_of_its_lines_names() {
        let read = read("REACH is '/laye/a' of AGENT by USER\nREACH is '/laye/b' of AGENT\n").unwrap_or_default();
        assert!(read.may_grant(Some(USER), AGENT));
    }

    #[test]
    fn a_line_that_does_not_read_is_an_error() {
        for (line, control) in [
            ("WRITE is '/laye/a' of ROOT", "a-line-of-the-tablet-is-about-reach"),
            ("REACH is '/laye/a' of ROOT by USER", "a-line-of-the-tablet-grants-nothing"),
            ("REACH is '/laye/a' of ANYONE by ROOT", "a-line-of-the-tablet-grants-nothing"),
            ("REACH is '/laye/a' of USER by", "a-line-of-the-tablet-names-nobody-after-by"),
            ("REACH is '/laye/a' of USER by ANYONE", "a-line-of-the-tablet-names-nobody-after-by"),
            ("REACH is '/laye/a' of USER by ROOTS", "a-line-of-the-tablet-names-what-is-no-level"),
            ("REACH is '/laye/a' by ROOT", "a-line-of-the-tablet-names-no-level"),
            ("REACH is of ROOT", "a-line-of-the-tablet-names-no-path"),
            ("REACH is '/laye/a'", "a-line-of-the-tablet-names-no-level"),
            ("REACH is '/laye/a' of ROOTS", "a-line-of-the-tablet-names-what-is-no-level"),
            ("REACH is /laye/a of ROOT", "a-path-of-the-tablet-is-quoted"),
        ] {
            let says = say(control, &[("line", line), ("level", "ROOTS"), ("path", "/laye/a")]);
            assert_eq!(read(line).err(), Some(says), "{line}");
        }
        let twice = read("REACH is '/laye/a' of ROOT\nREACH is '/laye/a' of USER\n");
        assert_eq!(twice.err(), Some(say("a-path-is-in-the-tablet-twice", &[("path", "/laye/a")])));
    }
}

// "but the tablet would be per deployer, not something we decide for everyone here"
/// 「[Fable 5.2] What holds of the tablet laye is built with, whoever wrote it. A deployment's build」
/// 「[Fable 5.2] runs these on its own tablet and nothing else (flake.nix, withTablet).」
#[cfg(test)]
mod any_tablet {
    use super::*;

    #[test]
    fn it_reads() {
        assert_eq!(tablet().err(), None);
    }

    // 「[Fable 5.2] laye's router is written by hand, so nothing builds it from the tablet. This holds」
    // 「[Fable 5.2] the two together from the router's side: every path under /laye/ that laye's」
    // 「[Fable 5.2] source writes out is named by a line of its own, and not left to the line that」
    // 「[Fable 5.2] holds the rest of /laye/ for ROOT.」
    #[test]
    fn every_path_under_laye_the_source_writes_out_has_its_own_line() {
        let tablet = tablet().unwrap_or_default();
        let sources = [
            include_str!("lib.rs"),
            include_str!("issuer.rs"),
            include_str!("connectors.rs"),
            include_str!("passkeys.rs"),
            include_str!("invitations.rs"),
            include_str!("island.rs"),
            include_str!("mail.rs"),
        ];
        let mut written = Vec::new();
        for source in sources {
            let mut rest = source;
            while let Some((_, from)) = rest.split_once("\"/laye/") {
                let Some((literal, after)) = from.split_once('"') else { break };
                let path = format!("/laye/{}", literal.split('?').next().unwrap_or_default());
                // 「[Fable 5.2] One that ends in a slash is the start of a path: asked with what follows.」
                written.push(if path.ends_with('/') { format!("{path}x") } else { path });
                rest = after;
            }
        }
        assert!(written.len() > 20, "the source's paths were read: {written:?}");
        for path in written {
            assert_ne!(tablet.of(&path).map(|(named, _)| named), Some("/laye/"), "{path} has no line of its own");
        }
    }
}
