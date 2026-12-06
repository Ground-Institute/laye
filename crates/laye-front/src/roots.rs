//! 「[Fable 5.2] Who is root at this laye: the one place that says.」

// "laye owns identity, laye owns login, laye owns A2A"
// "the root identities administer the laye or mycelia network, however we want to call it"
// "that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"
//
// 「[Fable 5.2] Seven places asked the list in laye's settings, each for itself: who logs」
// 「[Fable 5.2] in as a root, whom a passkey may be made for, whether a passkey and a token」
// 「[Fable 5.2] still stand, who invites, what a node is handed as its roots, and whose phone」
// 「[Fable 5.2] the island stands on. They ask here.」
//
// 「[Fable 5.2] Root is the User ground names as who administers this laye, by every route」
// 「[Fable 5.2] that User holds. A laye whose settings still list roots goes by the list, and」
// 「[Fable 5.2] says where the two differ. A laye whose settings list none goes by the User:」
// 「[Fable 5.2] with the pbt naming a person laye keeps no User for, nobody is root there.」

use std::sync::RwLock;

/// 「[Fable 5.2] The routes that are root at this laye: a did:key, or an account as its」
/// 「[Fable 5.2] provider names it.」
#[derive(Debug, Default)]
pub struct Roots {
    /// 「[Fable 5.2] Root as laye's settings list it: `root_identities`.」
    listed: Vec<String>,
    /// 「[Fable 5.2] Who ground says administers this laye, when its settings name what」
    /// 「[Fable 5.2] ground says (`governed_by`).」
    administrator: Option<String>,
    /// 「[Fable 5.2] Every route the User of that name holds, as laye last read them.」
    of_user: RwLock<Vec<String>>,
}

/// 「[Fable 5.2] Where the list and the User's routes differ.」
#[derive(Debug, Default, PartialEq)]
pub struct Differ {
    /// 「[Fable 5.2] Listed, and no route of the User ground names.」
    pub only_listed: Vec<String>,
    /// 「[Fable 5.2] A route of the User ground names, and not listed.」
    pub only_the_users: Vec<String>,
}

impl Roots {
    /// 「[Fable 5.2] Root as laye's settings list it, with nothing said by ground.」
    pub fn listed(listed: Vec<String>) -> Self {
        Roots::governed(listed, None)
    }

    /// 「[Fable 5.2] Root at a laye: what its settings list, and who ground says administers it.」
    pub fn governed(listed: Vec<String>, administrator: Option<String>) -> Self {
        Roots {
            listed,
            administrator,
            of_user: RwLock::new(Vec::new()),
        }
    }

    /// 「[Fable 5.2] The routes laye's settings list as root, whichever decides.」
    pub fn as_listed(&self) -> &[String] {
        &self.listed
    }

    /// 「[Fable 5.2] Who ground says administers this laye.」
    pub fn administrator(&self) -> Option<&str> {
        self.administrator.as_deref()
    }

    /// 「[Fable 5.2] Whether root goes by the User ground names: the settings list no root,」
    /// 「[Fable 5.2] and ground names somebody.」
    pub fn by_the_user(&self) -> bool {
        self.listed.is_empty() && self.administrator.is_some()
    }

    /// 「[Fable 5.2] The routes of the User ground names, as laye just read them. Kept until」
    /// 「[Fable 5.2] they are read again, so an etcd that does not answer changes nobody.」
    pub fn told(&self, routes: Vec<String>) {
        *self.of_user.write().unwrap_or_else(|p| p.into_inner()) = routes;
    }

    fn the_users(&self) -> Vec<String> {
        self.of_user
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// 「[Fable 5.2] Whether a route is root.」
    pub fn holds(&self, route: &str) -> bool {
        if self.by_the_user() {
            return self.the_users().iter().any(|r| r == route);
        }
        self.listed.iter().any(|r| r == route)
    }

    /// 「[Fable 5.2] Every route that is root, as a node is handed them.」
    pub fn all(&self) -> Vec<String> {
        if self.by_the_user() {
            return self.the_users();
        }
        self.listed.clone()
    }

    /// 「[Fable 5.2] Where the list and the User's routes differ, whichever decides.」
    pub fn differ(&self) -> Differ {
        let users = self.the_users();
        Differ {
            only_listed: self
                .listed
                .iter()
                .filter(|r| !users.contains(r))
                .cloned()
                .collect(),
            only_the_users: users
                .iter()
                .filter(|r| !self.listed.contains(r))
                .cloned()
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Differ, Roots};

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

    #[test]
    fn a_laye_that_lists_roots_goes_by_the_list_and_says_where_the_user_differs() {
        let roots = Roots::governed(
            vec!["github:1".into(), "did:key:old".into()],
            Some("sbvh".into()),
        );
        roots.told(vec!["github:1".into(), "did:key:device".into()]);
        assert!(!roots.by_the_user());
        assert!(roots.holds("did:key:old"));
        assert!(!roots.holds("did:key:device"));
        assert_eq!(
            roots.differ(),
            Differ {
                only_listed: vec!["did:key:old".into()],
                only_the_users: vec!["did:key:device".into()],
            }
        );
    }

    #[test]
    fn a_laye_that_lists_no_root_goes_by_the_user_ground_names() {
        let roots = Roots::governed(Vec::new(), Some("sbvh".into()));
        assert!(roots.by_the_user());
        assert!(
            !roots.holds("github:1"),
            "nobody is root before the User is read"
        );
        roots.told(vec!["github:1".into(), "did:key:device".into()]);
        assert!(roots.holds("github:1"));
        assert!(roots.holds("did:key:device"));
        assert_eq!(roots.all(), ["github:1", "did:key:device"]);
        roots.told(Vec::new());
        assert!(
            !roots.holds("github:1"),
            "the pbt names a person laye keeps no User for"
        );
    }

    #[test]
    fn a_laye_ground_says_nothing_of_lists_its_roots_or_has_none() {
        let roots = Roots::listed(Vec::new());
        assert!(!roots.by_the_user());
        roots.told(vec!["github:1".into()]);
        assert!(!roots.holds("github:1"));
    }
}
