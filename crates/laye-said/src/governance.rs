//! 「[Opus 5.6] What laye says to an agent, as the pbt in `governance/`.」

// "anywhere its hardcoded in the QNTX or laye code, all of it needs to be seen as part of the goal"
// "I want to be the one in control of Governance"
//
// 「[Opus 5.6] A control's name is what the code asks for, its msg what is said. The words are the」
// 「[Opus 5.6] person's to change there, in the vault too (ADR-049), so no test holds them to be any.」
// 「[Opus 5.6] What an agent or a person said is never inside a control, so it reaches the agent」
// 「[Opus 5.6] whatever a control is changed to, or taken out.」

use std::collections::HashMap;
use std::sync::LazyLock;

const WRITTEN: [(&str, &str); 6] = [
    (
        "asked-of-a-person.pbt",
        include_str!("../governance/asked-of-a-person.pbt"),
    ),
    ("collected.pbt", include_str!("../governance/collected.pbt")),
    ("laye-is.pbt", include_str!("../governance/laye-is.pbt")),
    ("refusals.pbt", include_str!("../governance/refusals.pbt")),
    ("signa.pbt", include_str!("../governance/signa.pbt")),
    ("taken-out.pbt", include_str!("../governance/taken-out.pbt")),
];

type Controls = HashMap<String, String>;

static CONTROLS: LazyLock<Result<Controls, String>> = LazyLock::new(|| read(&WRITTEN));

/// 「[Opus 5.6] What the control called `name` says, each `${key}` in it the value given with that」
/// 「[Opus 5.6] key. One that was taken out says nothing. Where the pbt does not read, that is what」
/// 「[Opus 5.6] is said, with the file and the line.」
pub fn say(name: &str, values: &[(&str, &str)]) -> String {
    match CONTROLS.as_ref() {
        Ok(controls) => controls
            .get(name)
            .map(|msg| filled(msg, values))
            .unwrap_or_default(),
        Err(why) => why.clone(),
    }
}

/// 「[Opus 5.6] Each of `said` that says something, after the other.」
pub fn together(between: &str, said: &[&str]) -> String {
    let said: Vec<&str> = said.iter().copied().filter(|s| !s.is_empty()).collect();
    said.join(between)
}

/// 「[Opus 5.6] msg with each `${key}` its value. What a value holds is not looked into again.」
fn filled(msg: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = msg;
    while let Some((before, from)) = rest.split_once("${") {
        out.push_str(before);
        let value = from
            .split_once('}')
            .and_then(|(key, after)| Some((values.iter().find(|(k, _)| *k == key)?.1, after)));
        match value {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push_str("${");
                rest = from;
            }
        }
    }
    out.push_str(rest);
    out
}

fn read(files: &[(&str, &str)]) -> Result<Controls, String> {
    let mut all = Controls::new();
    for (file, text) in files {
        let mut reader = Reader {
            file,
            text,
            rest: text,
        };
        while let Some((name, msg)) = reader.control()? {
            if all.contains_key(&name) {
                return Err(reader.wrong(&format!("the control {name} is there already")));
            }
            all.insert(name, msg);
        }
    }
    Ok(all)
}

/// 「[Opus 5.6] pbt as ground writes it (Ground-Code, libpbt/pbt/read.d): a # to the end of its line」
/// 「[Opus 5.6] is a comment, and nothing is escaped in a quoted value or one in backticks.」
struct Reader<'a> {
    file: &'a str,
    text: &'a str,
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn wrong(&self, what: &str) -> String {
        let read = self.text.len() - self.rest.len();
        let line = 1 + self.text.bytes().take(read).filter(|b| *b == b'\n').count();
        format!("governance/{}:{line}: {what}", self.file)
    }

    fn between(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            if !self.rest.starts_with('#') {
                return;
            }
            self.rest = self.rest.split_once('\n').map_or("", |(_, after)| after);
        }
    }

    fn word(&mut self) -> &'a str {
        let end = self
            .rest
            .find(|c: char| c.is_whitespace() || ":{}\"`#".contains(c))
            .unwrap_or(self.rest.len());
        let (word, after) = self.rest.split_at(end);
        self.rest = after;
        word
    }

    fn takes(&mut self, c: char) -> bool {
        self.between();
        match self.rest.strip_prefix(c) {
            Some(after) => {
                self.rest = after;
                true
            }
            None => false,
        }
    }

    fn value(&mut self) -> Result<String, String> {
        self.between();
        for quote in ['"', '`'] {
            if let Some(from) = self.rest.strip_prefix(quote) {
                let Some((value, after)) = from.split_once(quote) else {
                    return Err(self.wrong("a quoted value is not closed"));
                };
                self.rest = after;
                return Ok(value.into());
            }
        }
        Err(self.wrong("a value stands in quotes or backticks"))
    }

    /// 「[Opus 5.6] The next control, its name and its msg; None at the end of the file.」
    fn control(&mut self) -> Result<Option<(String, String)>, String> {
        self.between();
        if self.rest.is_empty() {
            return Ok(None);
        }
        let block = self.word();
        if block != "control" {
            return Err(self.wrong(&format!(
                "a control is what stands here, and this is {block}"
            )));
        }
        if !self.takes('{') {
            return Err(self.wrong("a control begins with {"));
        }
        let (mut name, mut msg) = (String::new(), String::new());
        while !self.takes('}') {
            if self.rest.is_empty() {
                return Err(self.wrong("a control is not closed"));
            }
            let field = self.word();
            if field != "name" && field != "msg" {
                return Err(self.wrong(&format!(
                    "a control here has a name and a msg, and this is {field}"
                )));
            }
            if !self.takes(':') {
                return Err(self.wrong(&format!("{field} is followed by :")));
            }
            let value = self.value()?;
            if field == "name" {
                name = value;
            } else {
                msg = value;
            }
        }
        if name.is_empty() {
            return Err(self.wrong("a control has no name"));
        }
        Ok(Some((name, msg)))
    }
}

#[cfg(test)]
mod tests {
    use super::{WRITTEN, filled, read};

    #[test]
    fn what_is_written_is_what_is_said() {
        let said = read(&[(
            "a.pbt",
            "# a \"note\" {\ncontrol {\n  name: \"a\" # after\n  msg: \"You are ${who}.\n\n# no note\"\n}\ncontrol { msg: `with \"quotes\"` name: \"b\" }\n",
        )])
        .unwrap_or_default();
        assert_eq!(
            said.get("a").map(String::as_str),
            Some("You are ${who}.\n\n# no note")
        );
        assert_eq!(said.get("b").map(String::as_str), Some("with \"quotes\""));
        assert_eq!(
            filled("${who} and ${other}", &[("who", "${it}"), ("it", "never")]),
            "${it} and ${other}"
        );
    }

    #[test]
    fn what_does_not_read_says_where() {
        for (text, why) in [
            (
                "control {\n  name: \"a\"\n  msg: \"never closed\n}\n",
                "governance/a.pbt:3: a quoted value is not closed",
            ),
            (
                "control {\n  name: \"a\"\n  mgs: \"x\"\n}\n",
                "governance/a.pbt:3: a control here has a name and a msg, and this is mgs",
            ),
            (
                "scope {\n}\n",
                "governance/a.pbt:1: a control is what stands here, and this is scope",
            ),
        ] {
            assert_eq!(read(&[("a.pbt", text)]), Err(why.to_string()));
        }
    }

    /// 「[Opus 5.6] The pbt that is built in reads.」
    #[test]
    fn the_pbt_here_reads() {
        assert_eq!(read(&WRITTEN).err(), None);
    }
}
