//! 「[Fable 5.2] What laye does at its own names, each thing defined once: its signa and their sigils.」

// "can't laye have like a normal API ?"
// "with like openapi json"
// "Signum and Signa"
// "like what QNTX does"
// "and just follow that model"
//
// 「[Fable 5.2] The model is QNTX's ADR-039, and the shapes are those of its」
// 「[Fable 5.2] plugin/grpc/protocol/sigil.proto, by the same names. A sigil says what it is for, what」
// 「[Fable 5.2] comes out and where it answers; the path it answers at, its place in the openapi」
// 「[Fable 5.2] document and its name there are all read from that one value. The function that」
// 「[Fable 5.2] answers is not here: a function is not a shape. Who reaches a sigil is the Tablet of」
// 「[Fable 5.2] Reach's to say, by the path it answers at.」

use std::sync::LazyLock;

use laye_said::governance::say;
use serde_json::{Map, Value, json};

use crate::reach::Tablet;

/// 「[Fable 5.2] The sigils of one subject.」
pub struct Signum {
    pub name: &'static str,
    /// 「[Fable 5.2] What it is for, in words.」
    pub description: String,
    pub sigils: Vec<Sigil>,
}

/// 「[Fable 5.2] One thing laye does.」
pub struct Sigil {
    pub name: &'static str,
    /// 「[Fable 5.2] What it is for, in words, for somebody who has never seen the code.」
    pub does: String,
    /// 「[Fable 5.2] What comes out, by field. None of laye's sigils takes anything yet: the first」
    /// 「[Fable 5.2] that does brings what goes in with it.」
    pub gives: Vec<Field>,
    /// 「[Fable 5.2] Where it answers.」
    pub http: Endpoint,
}

/// 「[Fable 5.2] One thing a sigil's answer carries, at the top of the answer.」
pub struct Field {
    pub name: &'static str,
    pub says: String,
}

/// 「[Fable 5.2] A sigil's form over HTTP: the method and the whole path.」
pub struct Endpoint {
    pub method: &'static str,
    pub path: &'static str,
}

// "with like openapi json"
/// 「[Fable 5.2] Where laye's openapi document is served.」
pub const DOCUMENT: &str = "/laye/openapi.json";

// "invitations_"
pub const INVITATIONS: &str = "invitations";
// "joined"
pub const JOINED: &str = "joined";
// "list"
pub const LIST: &str = "list";
// "make"
pub const MAKE: &str = "make";

fn gives(name: &'static str, control: &str) -> Field {
    Field {
        name,
        says: say(control, &[]),
    }
}

static SIGNA: LazyLock<Vec<Signum>> = LazyLock::new(|| {
    vec![Signum {
        name: INVITATIONS,
        description: say("invitations", &[]),
        sigils: vec![
            Sigil {
                name: JOINED,
                does: say("invitations-joined", &[]),
                gives: vec![
                    gives("days", "invitations-joined-days"),
                    gives("today", "invitations-joined-today"),
                    gives("undated", "invitations-joined-undated"),
                ],
                http: Endpoint {
                    method: "GET",
                    path: "/laye/invitations/joined",
                },
            },
            Sigil {
                name: LIST,
                does: say("invitations-list", &[]),
                gives: vec![gives("invitations", "invitations-list-invitations")],
                http: Endpoint {
                    method: "GET",
                    path: "/laye/invitations/list",
                },
            },
            Sigil {
                name: MAKE,
                does: say("invitations-make", &[]),
                gives: vec![
                    gives("number", "invitations-make-number"),
                    gives("link", "invitations-make-link"),
                ],
                http: Endpoint {
                    method: "POST",
                    path: "/laye/invitations/make",
                },
            },
        ],
    }]
});

/// 「[Fable 5.2] Every signum laye holds.」
pub fn signa() -> &'static [Signum] {
    &SIGNA
}

/// 「[Fable 5.2] A sigil's name in the document and wherever it is offered: the signum, then the」
/// 「[Fable 5.2] sigil, as QNTX's toolNameOf.」
pub fn named(signum: &str, sigil: &str) -> String {
    format!("{signum}_{sigil}")
}

/// 「[Fable 5.2] The sigil that answers a method at a path: its signum's name and its own.」
pub fn at(method: &str, path: &str) -> Option<(&'static str, &'static str)> {
    signa().iter().find_map(|signum| {
        signum
            .sigils
            .iter()
            .find(|sigil| sigil.http.method == method && sigil.http.path == path)
            .map(|sigil| (signum.name, sigil.name))
    })
}

/// 「[Fable 5.2] laye's openapi document: every path the Tablet of Reach names and who its line」
/// 「[Fable 5.2] names for it, with each sigil's operation laid in where it answers. As on QNTX, a」
/// 「[Fable 5.2] path the tablet does not name is not served, so the document does not say it either.」
pub fn document(tablet: &Tablet) -> Value {
    let mut paths = Map::new();
    for (path, row) in tablet.lines() {
        paths.insert(path.to_string(), json!({ "x-laye-reach": row.named }));
    }
    for signum in signa() {
        for sigil in &signum.sigils {
            let Some(held) = paths.get_mut(sigil.http.path).and_then(Value::as_object_mut) else {
                continue;
            };
            let given: Map<String, Value> = sigil
                .gives
                .iter()
                .map(|field| (field.name.to_string(), json!({ "description": field.says })))
                .collect();
            let operation = json!({
                "summary": sigil.does,
                "tags": [signum.name],
                "x-laye-reach": held.get("x-laye-reach").cloned().unwrap_or_default(),
                "x-laye-sigil": named(signum.name, sigil.name),
                "parameters": [],
                "responses": { "200": {
                    "description": sigil.does,
                    "content": { "application/json": { "schema": {
                        "type": "object",
                        "properties": given,
                    } } },
                } },
            });
            held.insert(sigil.http.method.to_lowercase(), operation);
        }
    }
    let tags: Vec<Value> = signa()
        .iter()
        .map(|signum| json!({ "name": signum.name, "description": signum.description }))
        .collect();
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "laye",
            "summary": say("laye", &[]),
            "description": say("openapi-of-laye", &[]),
            "version": env!("CARGO_PKG_VERSION"),
        },
        "tags": tags,
        "paths": paths,
    })
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn tablet() -> Tablet {
        crate::reach::tablet().unwrap_or_default()
    }

    // "# invitations_ / joined / list / make"
    #[test]
    fn laye_holds_the_invitations_signum_and_its_three_sigils() {
        let held: Vec<(&str, Vec<String>)> = signa()
            .iter()
            .map(|signum| {
                let sigils = signum.sigils.iter().map(|s| named(signum.name, s.name)).collect();
                (signum.name, sigils)
            })
            .collect();
        assert_eq!(
            held,
            [(
                "invitations",
                vec![
                    "invitations_joined".to_string(),
                    "invitations_list".to_string(),
                    "invitations_make".to_string(),
                ]
            )]
        );
    }

    #[test]
    fn every_sigil_says_what_it_is_for_and_what_it_gives() {
        for signum in signa() {
            assert!(!signum.description.is_empty(), "{} says nothing of itself", signum.name);
            for sigil in &signum.sigils {
                let name = named(signum.name, sigil.name);
                assert!(!sigil.does.is_empty(), "{name} does not say what it is for");
                assert!(!sigil.gives.is_empty(), "{name} gives nothing");
                for field in &sigil.gives {
                    assert!(!field.says.is_empty(), "{name} gives {} and says nothing of it", field.name);
                }
            }
        }
    }

    #[test]
    fn a_sigil_is_found_by_its_method_and_its_path_alone() {
        assert_eq!(at("GET", "/laye/invitations/joined"), Some((INVITATIONS, JOINED)));
        assert_eq!(at("POST", "/laye/invitations/make"), Some((INVITATIONS, MAKE)));
        assert_eq!(at("GET", "/laye/invitations/make"), None);
        assert_eq!(at("GET", "/laye/invitations"), None);
    }

    #[test]
    fn the_document_holds_an_operation_for_every_sigil_in_its_own_words() {
        let document = document(&tablet());
        for signum in signa() {
            for sigil in &signum.sigils {
                let operation = &document["paths"][sigil.http.path][sigil.http.method.to_lowercase()];
                let name = named(signum.name, sigil.name);
                assert_eq!(operation["x-laye-sigil"], name);
                assert_eq!(operation["summary"], sigil.does, "{name}");
                assert_eq!(operation["x-laye-reach"], json!(["ROOT"]), "{name}");
                for field in &sigil.gives {
                    let said = &operation["responses"]["200"]["content"]["application/json"]["schema"]
                        ["properties"][field.name]["description"];
                    assert_eq!(*said, field.says, "{name} gives {}", field.name);
                }
            }
        }
    }

    #[test]
    fn the_document_names_every_path_of_the_tablet_and_who_its_line_names() {
        let tablet = tablet();
        let document = document(&tablet);
        let paths = document["paths"].as_object().cloned().unwrap_or_default();
        assert_eq!(paths.len(), tablet.paths().len());
        assert_eq!(paths["/laye/challenge"]["x-laye-reach"], json!(["ANYONE"]));
        assert_eq!(paths["/laye/openapi.json"]["x-laye-reach"], json!(["ROOT"]));
    }
}

// "but the tablet would be per deployer, not something we decide for everyone here"
/// 「[Fable 5.2] What holds of the tablet laye is built with, whoever wrote it (flake.nix, withTablet).」
#[cfg(test)]
mod any_tablet {
    use super::*;

    // 「[Fable 5.2] A sigil whose path no line names would be ROOT's by the rest of /laye/, and absent」
    // 「[Fable 5.2] from the document. Each has a line of its own.」
    #[test]
    fn the_tablet_names_every_path_a_sigil_answers_at() {
        let tablet = crate::reach::tablet().unwrap_or_default();
        for signum in signa() {
            for sigil in &signum.sigils {
                assert_eq!(
                    tablet.of(sigil.http.path).map(|(named, _)| named),
                    Some(sigil.http.path),
                    "{}",
                    named(signum.name, sigil.name)
                );
            }
        }
    }
}
