//! "only RNS is allowed to own this capability, not laye itself"
//!
//! 「[Fable 5.2] laye sends nothing to a phone by itself: rns.rs and speaks.rs give RNS what stands on it.」
//! 「[Fable 5.2] What is left here is the App's side of a question: the page the App opens at it, and the」
//! 「[Fable 5.2] press made there.」

use crate::collected::Collected;

/// 「[Opus 5.5] What was said, as one line: its words, cut at `at_most` characters.」
pub(crate) fn line(said: &str, at_most: usize) -> String {
    let said: String = said.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = said.chars().take(at_most).collect();
    if cut.chars().count() < said.chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// 「[Fable 5.2] The first sentence of what an agent answered: its first line, to where a sentence ends.」
pub(crate) fn first_sentence(answered: &str) -> String {
    let first = answered.trim().lines().next().unwrap_or_default();
    [". ", "! ", "? "]
        .iter()
        .filter_map(|end| first.split_once(end).map(|(sentence, _)| (sentence, end)))
        .min_by_key(|(sentence, _)| sentence.len())
        .map_or_else(
            || first.to_string(),
            |(sentence, end)| format!("{sentence}{}", end.trim()),
        )
}

/// 「[Opus 5.5] Where in the App the question `id` of `did` opens: laye://asked/<did>/<id>.」
pub fn asked_link(did: &str, id: &str) -> String {
    format!("asked/{did}/{id}")
}

/// 「[Opus 5.5] The name of the App's press on a question (asked_surface), as `decided` is the island's.」
pub const ANSWERED_EVENT: &str = "answered";

// "well, a quizz or a multiple choice could be. A"
// "and A combines with 1,2,3,4 / depending n which choice / A1, A2, A3, A4 / or Ae , which is entry by user"
/// 「[Opus 5.5] The provenance line as it stands while the person answers: the session's line before the turn it」
/// 「[Opus 5.5] asks in, each question answered so far as pdk draws it (`A` and the number of each option taken, or」
/// 「[Opus 5.5] `e` for their own words), and `A` for the turn of the question being answered, apart.」
pub fn provenance(asked: &crate::collected::Asked) -> (String, String) {
    let answered: String = asked
        .questions
        .iter()
        .zip(&asked.answers)
        .map(|(q, said)| {
            let number = |words: &str| {
                q.options
                    .iter()
                    .position(|o| o.label == words)
                    .map(|at| (at + 1).to_string())
            };
            let chose = number(said)
                .or_else(|| {
                    q.multi_select
                        .then(|| said.split(", ").map(number).collect::<Option<String>>())
                        .flatten()
                })
                .unwrap_or_else(|| "e".into());
            format!("A{chose}")
        })
        .collect();
    (format!("{}{answered}", asked.line), "A".into())
}

// "but it would work in the App, which is where i want it to be"
// "the provenance line being accurate in it is important to me."
/// 「[Opus 5.5] The question `c` holds, as the App draws it: A2UI's basic catalog, drawn by」
/// 「[Opus 5.5] the App itself (app/web/asked.ts), as the artifact the person agreed draws it (laye App: a」
/// 「[Opus 5.5] question waits): what was said in the session before it asked, its provenance line, who asks and」
/// 「[Opus 5.5] which of how many, the question, its options each with their words, more than one to choose where」
/// 「[Opus 5.5] the question takes more, a field for the person's own words, send and deny.」
/// 「[Opus 5.5] None where `c` holds no question.」
pub fn asked_surface(c: &Collected) -> Option<serde_json::Value> {
    let said = c.waiting.iter().find(|s| s.asked.is_some())?;
    let asked = said.asked.as_ref()?;
    let q = asked.question()?;
    let to = goes_to(c);
    let (at, of) = (asked.answers.len() + 1, asked.questions.len());
    let context = |option: &str| {
        serde_json::json!({
            "to": c.did, "collection": c.id, "id": said.id, "option": option,
            "picked": { "@path": "/picked" }, "own": { "@path": "/own" },
        })
    };
    let options: Vec<serde_json::Value> = q
        .options
        .iter()
        .map(|o| {
            let label = if o.description.trim().is_empty() {
                o.label.clone()
            } else {
                format!("{} — {}", o.label, o.description)
            };
            serde_json::json!({ "label": label, "value": o.label })
        })
        .collect();
    let (was, now) = provenance(asked);
    let mut root = vec!["line", "asking"];
    let mut components = vec![];
    if !asked.said.is_empty() {
        root.insert(0, "transcript");
        let mut lines = vec![];
        for (at, spoken) in asked.said.iter().enumerate() {
            let (who, says) = (format!("who{at}"), format!("says{at}"));
            // 「[Opus 5.5] The agent is said by the name its session holds at laye, as the person knows it.」
            let by = if spoken.who == "agent" {
                to.as_str()
            } else {
                spoken.who.as_str()
            };
            components.push(serde_json::json!({ "id": who, "component": "Text", "variant": "caption", "text": by }));
            components
                .push(serde_json::json!({ "id": says, "component": "Text", "text": spoken.says }));
            lines.push(who);
            lines.push(says);
        }
        components.push(
            serde_json::json!({ "id": "transcript", "component": "Column", "children": lines }),
        );
    }
    components.extend([
        serde_json::json!({ "id": "root", "component": "Column", "children": root }),
        serde_json::json!({ "id": "asking", "component": "Column", "children": ["head", "question", "options", "own", "presses"] }),
        serde_json::json!({ "id": "line", "component": "Row", "justify": "end", "children": ["line-was", "line-now"] }),
        serde_json::json!({ "id": "line-was", "component": "Text", "variant": "caption", "text": was }),
        serde_json::json!({ "id": "line-now", "component": "Text", "text": now }),
        serde_json::json!({ "id": "head", "component": "Text", "variant": "caption", "text": format!("{to} · {at}/{of}") }),
        serde_json::json!({ "id": "question", "component": "Text", "text": q.question }),
        serde_json::json!({ "id": "options", "component": "ChoicePicker",
          "variant": if q.multi_select { "multipleSelection" } else { "mutuallyExclusive" },
          "options": options, "value": { "@path": "/picked" } }),
        serde_json::json!({ "id": "own", "component": "TextField", "label": "your own words", "placeholder": "your own words", "value": { "@path": "/own" } }),
        serde_json::json!({ "id": "presses", "component": "Row", "children": ["send", "deny"] }),
        serde_json::json!({ "id": "send", "component": "Button", "child": "send-says",
          "action": { "event": { "name": ANSWERED_EVENT, "context": context(ANSWER) } } }),
        serde_json::json!({ "id": "send-says", "component": "Text", "text": "send" }),
        serde_json::json!({ "id": "deny", "component": "Button", "child": "deny-says",
          "action": { "event": { "name": ANSWERED_EVENT, "context": context(DENY) } } }),
        serde_json::json!({ "id": "deny-says", "component": "Text", "text": DENY }),
    ]);
    Some(serde_json::json!({ "a2ui": [{
        "version": "1.0",
        "createSurface": {
            "surfaceId": format!("laye/asked/{}", said.id),
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "dataModel": { "picked": [], "own": "" },
            "components": components,
        },
    }] }))
}

/// 「[Fable 5.2] Who a collection goes to: the agent's name, and the node that runs it where the node said its name.」
fn goes_to(c: &Collected) -> String {
    if c.node_name.is_empty() {
        c.to.clone()
    } else {
        format!("{} on {}", c.to, c.node_name)
    }
}

/// 「[Opus 5.5] The options laye says, and the act each is on the collection (lib.rs, act_on).」
/// 「[Opus 5.6] The island's slot 4 is 4a, 4b, 4c and 4d.」
pub const OPTIONS_AT_MOST: usize = 4;
pub const CHOOSE: &str = "this one";
/// 「[Opus 5.5] The App's send on a question: what was picked, or the person's own words.」
pub const ANSWER: &str = "answer";
pub const NEXT: &str = "next";
pub const SEND_NOW: &str = "send now";
pub const DELAY: &str = "delay";
pub const CANCEL: &str = "cancel";
pub const APPROVE: &str = "approve";
pub const DENY: &str = "deny";
pub const DISMISS: &str = "dismiss";

/// 「[Opus 5.5] The act an option laye said is, or none for one it did not say.」
pub fn act_of(option: &str) -> Option<&'static str> {
    match option {
        SEND_NOW | APPROVE => Some("release"),
        DELAY => Some("later"),
        CANCEL | DENY => Some("cancel"),
        DISMISS => Some("dismiss"),
        CHOOSE => Some("choose"),
        NEXT => Some("next"),
        _ => None,
    }
}

/// 「[Opus 5.6] Whether a press that is `act` takes the activity off the phone: every option that does not」
/// 「[Opus 5.6] settle as "stands" does (ios-common, Shown.swift).」
pub fn leaves(act: &str) -> bool {
    matches!(act, "later" | "cancel" | "dismiss")
}

/// 「[Opus 5.5] What a press sent, read: the surface it was on, the act its option is, and what」
/// 「[Opus 5.5] act_on is asked, {"to", "collection"}. Why it is none, with the surface where it names one.」
pub fn action(body: &[u8]) -> Result<(String, &'static str, serde_json::Value), (String, String)> {
    let said: serde_json::Value = serde_json::from_slice(body).map_err(|e| {
        (
            String::new(),
            format!("a press is A2UI's action message: {e}"),
        )
    })?;
    let text = |at: &str| said.pointer(at).and_then(|v| v.as_str());
    let surface = text("/action/surfaceId").unwrap_or_default().to_string();
    if text("/version") != Some("1.0") || !said.get("action").is_some_and(|a| a.is_object()) {
        return Err((surface, "a press is A2UI 1.0's action message".into()));
    }
    // 「[Opus 5.5] A press in the App on a question (asked_surface): what was picked or typed is the answer.」
    if text("/action/name") == Some(ANSWERED_EVENT) {
        return answered_in_app(&said, surface);
    }
    let option = text("/action/context/stands/option").unwrap_or_default();
    // 「[Fable 5.2] A press on a question the island drew with its own answers: what was pressed is the answer,」
    // 「[Fable 5.2] and laye takes only one the question offers (collected, chosen).」
    let answers = text("/action/context/asked").is_some();
    let act = if answers {
        "choose"
    } else if let Some(act) = act_of(option) {
        act
    } else {
        return Err((surface, format!("{option:?} is no option laye said")));
    };
    let (Some(to), Some(collection)) = (
        text("/action/context/to"),
        text("/action/context/collection"),
    ) else {
        return Err((
            surface,
            "a press names the collection it acts on: to and collection".into(),
        ));
    };
    // 「[Opus 5.5] A press on a question carries the option it was drawn with: only that is chosen.」
    let mut asked = serde_json::json!({ "to": to, "collection": collection });
    if act == "choose"
        && let Some(choice) = if answers {
            Some(option).filter(|pressed| !pressed.is_empty())
        } else {
            text("/action/context/choice")
        }
        && let Some(fields) = asked.as_object_mut()
    {
        fields.insert("says".into(), choice.into());
    }
    Ok((surface, act, asked))
}

/// 「[Opus 5.5] The App's press on a question, read: deny is cancel; send is the person's own words where」
/// 「[Opus 5.5] they wrote any (edit), else what they picked (choose), the options said with ", " between.」
fn answered_in_app(
    said: &serde_json::Value,
    surface: String,
) -> Result<(String, &'static str, serde_json::Value), (String, String)> {
    let context = said
        .pointer("/action/context")
        .unwrap_or(&serde_json::Value::Null);
    let field = |name: &str| context.get(name);
    let (Some(to), Some(collection), Some(id)) = (
        field("to").and_then(|v| v.as_str()),
        field("collection").and_then(|v| v.as_str()),
        field("id").and_then(|v| v.as_str()),
    ) else {
        return Err((
            surface,
            "a press on a question names it: to, collection and id".into(),
        ));
    };
    let mut asked = serde_json::json!({ "to": to, "collection": collection, "id": id });
    let act = match field("option").and_then(|v| v.as_str()).unwrap_or_default() {
        DENY => "cancel",
        ANSWER => {
            let own = field("own")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim();
            let picked: Vec<&str> = field("picked")
                .and_then(|v| v.as_array())
                .map(|p| p.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            if !own.is_empty() {
                if let Some(fields) = asked.as_object_mut() {
                    fields.insert("says".into(), own.into());
                }
                "edit"
            } else if !picked.is_empty() {
                if let Some(fields) = asked.as_object_mut() {
                    fields.insert("says".into(), picked.join(", ").into());
                }
                "choose"
            } else {
                return Err((
                    surface,
                    "nothing was picked and nothing written: pick an option, or write your own"
                        .into(),
                ));
            }
        }
        other => {
            return Err((
                surface,
                format!("{other:?} is no press on a question laye said"),
            ));
        }
    };
    Ok((surface, act, asked))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    /// 「[Opus 5.5] The createSurface the state holds.」
    fn created(state: &serde_json::Value) -> &serde_json::Value {
        &state["a2ui"][0]["createSurface"]
    }

    pub(super) fn component<'a>(state: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
        created(state)["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
    }

    #[test]
    fn a_press_is_read_as_the_act_its_option_is() {
        let pressed = |option: &str| {
            serde_json::json!({ "version": "1.0", "action": {
                "name": "decided", "surfaceId": "laye/waits", "sourceComponentId": "c0",
                "timestamp": "2026-11-28T09:00:00Z",
                "context": { "to": "did:key:zCumulus", "collection": "a", "stands": { "option": option, "says": option } },
            } })
            .to_string()
        };
        for (option, act) in [
            (SEND_NOW, "release"),
            (DELAY, "later"),
            (CANCEL, "cancel"),
            (APPROVE, "release"),
            (DENY, "cancel"),
        ] {
            let (surface, read, asked) = action(pressed(option).as_bytes()).unwrap();
            assert_eq!(surface, "laye/waits");
            assert_eq!(read, act, "{option}");
            assert_eq!(
                asked,
                serde_json::json!({ "to": "did:key:zCumulus", "collection": "a" })
            );
        }
        let (surface, why) = action(pressed("merge").as_bytes()).unwrap_err();
        assert_eq!(surface, "laye/waits");
        assert_eq!(why, "\"merge\" is no option laye said");
        assert!(action(b"{}").is_err());
    }

}

// "I dont want to see fake data"
// "i dont want to see one single edge case that i will not walk"
// "i want to see that i confirmed releasing something"
//
// 「[Fable 5.2] What laye says to the island in each case a person meets, written by the code that says it」
// 「[Fable 5.2] (island-cases.json beside this crate). The island's own check draws that file, so the picture」
// 「[Fable 5.2] a person judges is of what laye sends. The test fails when the file and the code differ;」
// 「[Fable 5.2] LAYE_WRITE_ISLAND_CASES=1 writes it anew.」
#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod cases {
    use super::tests::component;
    use super::*;
    use crate::collected::Said as Spoken;

    /// 「[Opus 5.5] A session that asks two questions, of which `answers` are answered, as the TEST QUIZ was.」
    fn asking(answers: &[&str]) -> Collected {
        let q = |question: &str, labels: &[&str], multi_select: bool| crate::collected::Question {
            question: question.into(),
            options: labels
                .iter()
                .map(|l| crate::collected::Choice {
                    label: (*l).into(),
                    description: format!("test option {l}"),
                })
                .collect(),
            multi_select,
            ..Default::default()
        };
        let asked = crate::collected::Asked {
            questions: vec![
                q("TEST QUIZ: which test colour?", &["red", "blue"], false),
                q(
                    "TEST QUIZ: which test shapes?",
                    &["circle", "square", "triangle"],
                    true,
                ),
            ],
            answers: answers.iter().map(|a| (*a).into()).collect(),
            line: "--?".into(),
            said: vec![
                crate::collected::Spoken {
                    who: "you".into(),
                    says: "This is a TEST QUIZ, harmless.".into(),
                },
                crate::collected::Spoken {
                    who: "agent".into(),
                    says: "You answered blue.".into(),
                },
            ],
            ..Default::default()
        };
        Collected {
            id: "c".into(),
            to: "Fia".into(),
            did: "did:key:zFia".into(),
            waiting: vec![Spoken {
                from: "Fia".into(),
                says: "TEST QUIZ: which test colour?".into(),
                id: "q".into(),
                asked: Some(asked),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    // 「[Opus 5.5] What the App is said for the question, kept at app/ci/asked.json, which the screens check draws」
    // 「[Opus 5.5] with the App's own asked.ts (app/ci/asked.html), so the picture is of what laye sends. The test fails」
    // 「[Opus 5.5] when the file and the code differ; LAYE_WRITE_ISLAND_CASES=1 writes it anew.」
    #[test]
    fn the_question_the_app_draws_is_what_this_code_says() {
        let now = format!(
            "{}\n",
            serde_json::to_string_pretty(&asked_surface(&asking(&[])).unwrap()).unwrap()
        );
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/ci/asked.json");
        if std::env::var("LAYE_WRITE_ISLAND_CASES").is_ok() {
            std::fs::write(path, &now).unwrap();
        }
        let kept = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            kept == now,
            "app/ci/asked.json is not what island.rs says now: LAYE_WRITE_ISLAND_CASES=1 writes it"
        );
    }

    // "the provenance line being accurate in it is important to me."
    // 「[Opus 5.5] The App draws what the artifact the person agreed draws: what was said, the provenance line with the」
    // 「[Opus 5.5] question's own A apart, who asks and which of how many, the question, its options, their own words,」
    // 「[Opus 5.5] send and deny.」
    #[test]
    fn the_app_draws_what_was_said_the_line_and_the_question_as_the_artifact_does() {
        let state = asked_surface(&asking(&[])).unwrap();
        let root: Vec<&str> = component(&state, "root")["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        assert_eq!(root, ["transcript", "line", "asking"]);
        assert_eq!(
            component(&state, "asking")["children"],
            serde_json::json!(["head", "question", "options", "own", "presses"])
        );
        assert_eq!(component(&state, "who0")["text"], "you");
        assert_eq!(component(&state, "who1")["text"], "Fia");
        assert_eq!(component(&state, "says1")["text"], "You answered blue.");
        assert_eq!(component(&state, "line-was")["text"], "--?");
        assert_eq!(component(&state, "line-now")["text"], "A");
        assert_eq!(component(&state, "head")["text"], "Fia · 1/2");
        assert_eq!(component(&state, "options")["variant"], "mutuallyExclusive");
    }

    // "and A combines with 1,2,3,4 / depending n which choice / A1, A2, A3, A4 / or Ae , which is entry by user"
    #[test]
    fn each_question_answered_stands_on_the_line_as_pdk_draws_it() {
        let blue = asking(&["blue"]);
        let state = asked_surface(&blue).unwrap();
        assert_eq!(component(&state, "line-was")["text"], "--?A2");
        assert_eq!(component(&state, "head")["text"], "Fia · 2/2");
        assert_eq!(component(&state, "options")["variant"], "multipleSelection");
        let asked = |c: &Collected| c.waiting[0].asked.clone().unwrap();
        assert_eq!(
            provenance(&asked(&asking(&["blue", "circle, triangle"]))).0,
            "--?A2A13"
        );
        assert_eq!(provenance(&asked(&asking(&["my own words"]))).0, "--?Ae");
    }
}
