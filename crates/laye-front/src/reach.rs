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

use std::collections::BTreeMap;

use laye_said::governance::say;

/// 「[Fable 5.2] What every line of the tablet is about.」
const SUBJECT: &str = "REACH";

/// 「[Fable 5.2] No level anybody holds: the path is answered without asking who is calling.」
pub const ANYONE: &str = "ANYONE";
/// 「[Fable 5.2] ROOT reaches everything, named on a line or not.」
pub const ROOT: &str = "ROOT";
/// 「[Fable 5.2] Somebody a root invited (QNTX's USER).」
pub const USER: &str = "USER";

/// 「[Fable 5.2] Every level a line may name. Anything else is a typo, and a typo that read would」
/// 「[Fable 5.2] widen or narrow a path without anybody deciding it.」
pub const LEVELS: [&str; 3] = [ANYONE, ROOT, USER];

/// 「[Fable 5.2] The tablet this laye was built with.」
static TABLET: &str = include_str!("../tablet-of-reach");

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
}

/// 「[Fable 5.2] The tablet this laye was built with, read. A tablet that does not read serves」
/// 「[Fable 5.2] nothing: whoever starts laye is told the line.」
pub fn tablet() -> Result<Tablet, String> {
    read(TABLET)
}

/// 「[Fable 5.2] A tablet read from its text: `REACH is '<path>' '<path>' of LEVEL LEVEL`, a line each.」
pub fn read(text: &str) -> Result<Tablet, String> {
    let mut rows = BTreeMap::new();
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
        // 「[Fable 5.2] `by` is who may grant, and nothing here reads one yet: a line using it would」
        // 「[Fable 5.2] read and mean nothing.」
        if said.contains(&"by") {
            return Err(say("a-line-of-the-tablet-names-an-actor", &[("line", line)]));
        }
        let mut sides = said.splitn(2, |field| *field == "of");
        let paths = sides.next().unwrap_or_default();
        let levels = sides.next().unwrap_or_default();
        if paths.is_empty() {
            return Err(say("a-line-of-the-tablet-names-no-path", &[("line", line)]));
        }
        if levels.is_empty() {
            return Err(say("a-line-of-the-tablet-names-no-level", &[("line", line)]));
        }
        for level in levels {
            if !LEVELS.contains(level) {
                return Err(say(
                    "a-line-of-the-tablet-names-what-is-no-level",
                    &[("line", line), ("level", level)],
                ));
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
    Ok(Tablet { rows })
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

    #[test]
    fn a_line_that_does_not_read_is_an_error() {
        for (line, control) in [
            ("WRITE is '/laye/a' of ROOT", "a-line-of-the-tablet-is-about-reach"),
            ("REACH is '/laye/a' of ROOT by ROOT", "a-line-of-the-tablet-names-an-actor"),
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
            include_str!("mycelia_door.rs"),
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
