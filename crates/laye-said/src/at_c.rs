// "can't we have it work in a way that we dont need to build the same parser twice?"
// "c should not care about a bad sender"
// "but these are' layes' what  if laye adds another one"

//! 「[Opus 5.5] What at laye's name is C's to answer first, named once, here. C decides by it at its」
//! 「[Opus 5.5] door, and C's deploy routes to C only what it names (Ground-Institute/laye.ground.institute,」
//! 「[Opus 5.5] ci/c.nix). A path laye adds here reaches C with the laye commit C next builds.」
//! 「[Opus 5.5] A segment `:name` is a name, which holds no '.'; any other `:` segment is one segment.」
//! 「[Opus 5.6] `:taken` is a Task's id with A2A's `:cancel` on it.」

/// 「[Opus 5.5] Each method and path C answers first.」
pub const AT_C: &[(&str, &str)] = &[
    ("POST", "/auth/admit"),
    ("POST", "/i/name"),
    ("POST", "/laye/kept/import"),
    ("POST", "/laye/kept/export"),
    ("POST", "/laye/kept/let-in"),
    ("POST", "/laye/passkey/signin/begin"),
    ("POST", "/laye/passkey/signin/finish"),
    ("GET", "/laye/passkey/me"),
    ("GET", "/laye/door/home"),
    ("GET", "/laye/door/home/result"),
    ("POST", "/laye/door/send"),
    ("GET", "/laye/collected"),
    ("GET", "/laye/collected/watch"),
    ("POST", "/laye/collected/:act"),
    ("POST", "/api/laye/collected/:act"),
    ("POST", "/a2a/:name/message:send"),
    ("GET", "/a2a/:name/tasks/:id"),
    ("POST", "/a2a/:name/tasks/:taken"),
    ("GET", "/am/statusline"),
    ("GET", "/am/statusline/:id"),
];

/// 「[Opus 5.5] What a person does with what waits for an agent: what `:act` may be.」
pub const ACTS: &[&str] = &["act", "release", "into", "hold", "later", "cancel", "edit"];

/// 「[Opus 5.6] The Task `<id>:cancel` names, as A2A cancels one.」
pub fn taken_back(segment: &str) -> Option<&str> {
    segment.strip_suffix(":cancel").filter(|id| !id.is_empty())
}

/// 「[Opus 5.5] Whether a request is C's to answer first.」
pub fn at_c(method: &str, path: &str) -> bool {
    AT_C.iter()
        .any(|(m, pattern)| *m == method && matches(pattern, path))
}

// "just get isn't very useful"
/// 「[Opus 5.6] The pattern above a request is under, which names its span. None for what is not C's to」
/// 「[Opus 5.6] answer first.」
pub fn route(method: &str, path: &str) -> Option<&'static str> {
    AT_C.iter()
        .find(|(m, pattern)| *m == method && matches(pattern, path))
        .map(|(_, pattern)| *pattern)
}

fn matches(pattern: &str, path: &str) -> bool {
    let want: Vec<&str> = pattern.split('/').collect();
    let got: Vec<&str> = path.split('/').collect();
    want.len() == got.len()
        && want.iter().zip(&got).all(|(w, g)| match *w {
            ":name" => !g.is_empty() && !g.contains('.'),
            ":act" => ACTS.contains(g),
            ":taken" => taken_back(g).is_some(),
            w if w.starts_with(':') => !g.is_empty(),
            w => w == *g,
        })
}

/// 「[Opus 5.5] Where Cloudflare routes to C at a name: each path up to its first `:` segment, and all」
/// 「[Opus 5.5] under it (*) when it has one. Each is named once; a route already under another is not.」
///
/// "i tried to release a message from Fia to Maria, it did not do anything"
/// 「[Fable 5.2] Cloudflare matches a route against the whole URL, its query too: `/am/statusline` is not」
/// 「[Fable 5.2] `/am/statusline?format=json`, which is how every machine asks for what was released to」
/// 「[Fable 5.2] its sessions. From 2026-12-08 that went past C, and nothing C let go reached a session.」
/// 「[Fable 5.2] So each ends in `*`; C still decides by at_c, and what is not its own goes on.」
pub fn routes(name: &str) -> Vec<String> {
    let mut paths: Vec<String> = AT_C
        .iter()
        .map(|(_, pattern)| match pattern.split_once("/:") {
            Some((head, _)) => format!("{head}/*"),
            None => format!("{pattern}*"),
        })
        .collect();
    paths.sort();
    paths.dedup();
    let under = |p: &str, of: &str| {
        of.strip_suffix('*')
            .is_some_and(|prefix| p != of && p.starts_with(prefix))
    };
    let kept: Vec<String> = paths
        .iter()
        .filter(|p| !paths.iter().any(|of| under(p, of)))
        .cloned()
        .collect();
    kept.into_iter().map(|p| format!("{name}{p}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_cs_is_asked_of_c_and_nothing_else_is() {
        assert!(at_c("POST", "/a2a/Slate/message:send"));
        assert!(at_c("GET", "/a2a/Ada%20Lovelace/tasks/01a1"));
        assert!(
            !at_c("GET", "/a2a/agent.json/tasks/01a1"),
            "a name holds no '.'"
        );
        assert!(!at_c("GET", "/a2a/Slate/tasks/"));
        assert!(at_c("POST", "/a2a/Slate/tasks/01a1:cancel"));
        assert!(!at_c("POST", "/a2a/Slate/tasks/01a1"));
        assert!(!at_c("POST", "/a2a/Slate/tasks/:cancel"));
        assert!(at_c("GET", "/am/statusline/n-1"));
        assert!(!at_c("GET", "/am/statusline/n-1/more"));
        assert!(at_c("POST", "/auth/admit"));
        assert!(!at_c("GET", "/auth/admit"));
        assert!(at_c("POST", "/laye/collected/release"));
        assert!(at_c("POST", "/api/laye/collected/act"));
        assert!(!at_c("POST", "/laye/collected/burn"));
        assert!(!at_c("GET", "/laye/me"));
        assert!(!at_c("GET", "/"));
    }

    #[test]
    fn a_request_is_named_by_its_pattern_and_never_by_what_it_carries() {
        assert_eq!(route("GET", "/am/statusline"), Some("/am/statusline"));
        assert_eq!(route("GET", "/am/statusline/n-1"), Some("/am/statusline/:id"));
        assert_eq!(route("GET", "/a2a/Slate/tasks/01a1"), Some("/a2a/:name/tasks/:id"));
        assert_eq!(route("POST", "/am/statusline"), None);
        assert_eq!(route("GET", "/laye/me"), None);
    }

    #[test]
    fn only_what_is_cs_is_routed_to_c() {
        let routes = routes("laye.ground.institute");
        assert_eq!(
            routes,
            [
                "laye.ground.institute/a2a/*",
                "laye.ground.institute/am/statusline*",
                "laye.ground.institute/api/laye/collected/*",
                "laye.ground.institute/auth/admit*",
                "laye.ground.institute/i/name*",
                "laye.ground.institute/laye/collected*",
                "laye.ground.institute/laye/door/home*",
                "laye.ground.institute/laye/door/send*",
                "laye.ground.institute/laye/kept/export*",
                "laye.ground.institute/laye/kept/import*",
                "laye.ground.institute/laye/kept/let-in*",
                "laye.ground.institute/laye/passkey/me*",
                "laye.ground.institute/laye/passkey/signin/begin*",
                "laye.ground.institute/laye/passkey/signin/finish*",
            ]
        );
        let routed = |path: &str| {
            routes.iter().any(|r| {
                let p = r.trim_start_matches("laye.ground.institute");
                p.strip_suffix('*')
                    .map_or(p == path, |prefix| path.starts_with(prefix))
            })
        };
        for (method, pattern) in AT_C {
            let path = pattern
                .replace(":name", "Slate")
                .replace(":act", "release")
                .replace(":id", "01a1")
                .replace(":taken", "01a1:cancel");
            assert!(routed(&path), "{method} {path} reaches C");
            let asked = format!("{path}?format=json");
            assert!(routed(&asked), "{method} {asked} reaches C");
        }
        for path in [
            "/",
            "/laye/me",
            "/laye/passkey/enrol/begin",
            "/auth/token",
            "/health",
        ] {
            assert!(!routed(path), "{path} does not reach C");
        }
    }
}
