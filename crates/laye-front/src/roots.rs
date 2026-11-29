//! 「[Fable 5.2] Who is root at this laye: the one place that says.」

// "laye owns identity, laye owns login, laye owns A2A"
// "the root identities administer the laye or mycelia network, however we want to call it"
//
// 「[Fable 5.2] Seven places asked the list in laye's settings, each for itself: who logs」
// 「[Fable 5.2] in as a root, whom a passkey may be made for, whether a passkey and a token」
// 「[Fable 5.2] still stand, who invites, what a node is handed as its roots, and whose phone」
// 「[Fable 5.2] the island stands on. They ask here now, and are answered as they were: by the」
// 「[Fable 5.2] list. Root becoming the User ground names is then changed here and nowhere else.」

/// 「[Fable 5.2] The routes that are root at this laye: a did:key, or an account as its」
/// 「[Fable 5.2] provider names it.」
#[derive(Clone, Debug, Default)]
pub struct Roots {
    listed: Vec<String>,
}

impl Roots {
    /// 「[Fable 5.2] Root as laye's settings list it: `root_identities`.」
    pub fn listed(listed: Vec<String>) -> Self {
        Roots { listed }
    }

    /// 「[Fable 5.2] Whether a route is root.」
    pub fn holds(&self, route: &str) -> bool {
        self.listed.iter().any(|r| r == route)
    }

    /// 「[Fable 5.2] Every route that is root, as a node is handed them.」
    pub fn all(&self) -> &[String] {
        &self.listed
    }
}

#[cfg(test)]
mod tests {
    use super::Roots;

    #[test]
    fn a_route_is_root_when_it_is_listed_and_as_it_is_written() {
        let roots = Roots::listed(vec!["did:key:z6MkRoot".into(), "github:1".into()]);
        assert!(roots.holds("did:key:z6MkRoot"));
        assert!(roots.holds("github:1"));
        assert!(!roots.holds("github:2"));
        assert!(!roots.holds("GitHub:1"));
        assert_eq!(roots.all(), ["did:key:z6MkRoot", "github:1"]);
        assert!(!Roots::default().holds("github:1"));
    }
}
