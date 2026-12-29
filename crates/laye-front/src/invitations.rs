//! Who a root let in: the invitations laye holds.

// "the network is invite only"
// "and i own the invites"
// "and i can kick anyone off for whatever reason"
// "my did is one of the did's that is allowed to hold authority over invites, because its like part of laye deployment code. which is a different repo from the public laye repo"
// "for inviting someone, the user story already exists in a way"

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use laye_me::SignedBinding;
use serde::{Deserialize, Serialize};

/// One provider the invited person may sign in with, and their account there:
/// an address, a username, or the provider's id for them. As QNTX's
/// InvitationAccount.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub provider: String,
    pub account: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    pub id: String,
    pub accounts: Vec<Account>,
    pub invited_by: String,
    pub created_at: u64,
    #[serde(default)]
    pub cancelled_at: Option<u64>,
    /// The account it let in, once somebody signed in on it.
    #[serde(default)]
    pub accepted_by: Option<String>,
    /// 「[Fable 5.2] When it let that account in. One let in before laye kept this has none.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at: Option<u64>,
    /// Kicked: the one it let in is out.
    #[serde(default)]
    pub kicked_at: Option<u64>,
    /// "As ROOT i send an invite link to a friend, i enter their e-mail address"
    /// Where the invitation was mailed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    // "invitation link with max x who can claim"
    /// 「[Fable 5.2] What the link carries. Whoever signs in holding it takes a seat.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// 「[Fable 5.2] How many may claim the link.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seats: Option<u32>,
    /// 「[Fable 5.2] Who claimed the link, each by the account they signed in with.」
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed: Vec<Claimed>,
    // "if it's not directly tied to like a Luma event, then what we could do is just number them sequentially"
    /// 「[Opus 5.6] What an invitation that is a link is called: 1, 2, 3.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    /// 「[Opus 5.6] From when the link is not claimed anymore. Who claimed it stays in.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

/// 「[Opus 5.6] How long a link is there to be claimed: a week, always.」
pub const CLAIMED_WITHIN: u64 = 7 * 24 * 60 * 60;

/// 「[Fable 5.2] One seat of a link, taken.」
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claimed {
    pub account: String,
    pub at: u64,
    // "and i can kick anyone off for whatever reason"
    /// 「[Fable 5.2] Kicked: this one is out, and the seat stays taken.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kicked_at: Option<u64>,
}

/// 「[Fable 5.2] What laye answers somebody signing in, of the invitations it holds.」
#[derive(Debug, PartialEq)]
pub(crate) enum Admitted {
    /// 「[Fable 5.2] Let in, as this account.」
    In(String),
    /// 「[Fable 5.2] No invitation names them, and they hold no link.」
    Nobody,
    /// 「[Fable 5.2] The link they hold does not let them in, and why.」
    Refused(String),
}

/// 「[Fable 5.2] How many days joined counts, the last of them today.」
pub const DAYS: usize = 20;

const A_DAY: u64 = 24 * 60 * 60;

/// 「[Fable 5.2] Who joined, by the day they did.」
#[derive(Debug, PartialEq)]
pub struct Joined {
    /// 「[Fable 5.2] A UTC day each, oldest first; the last is the day of `now`.」
    pub days: [u32; DAYS],
    /// 「[Fable 5.2] Let in before laye kept the day: in no day.」
    pub undated: u32,
}

impl Invitation {
    // "invitations_ / joined / list / make"
    /// 「[Fable 5.2] What the invitations signum says an invitation is. One its administrator took」
    /// 「[Fable 5.2] back is said as that, and as nothing it is not.」
    pub fn said_as(&self, now: u64) -> &'static str {
        if self.kicked_at.is_some() || self.cancelled_at.is_some() {
            "withdrawn"
        } else if self.accepted_by.is_some() || !self.claimed.is_empty() {
            "claimed"
        } else if self.expires_at.is_some_and(|at| now >= at) {
            "expired"
        } else {
            "not claimed"
        }
    }

    pub fn state(&self, now: u64) -> &'static str {
        if self.kicked_at.is_some() {
            "kicked"
        } else if self.cancelled_at.is_some() {
            "cancelled"
        } else if self.accepted_by.is_some() {
            "accepted"
        } else if self.for_one() && self.seats_left() == 0 {
            "claimed"
        } else if self.code.is_some() && self.seats_left() == 0 {
            "full"
        } else if self.expires_at.is_some_and(|at| now >= at) {
            "expired"
        } else {
            "open"
        }
    }

    /// 「[Opus 5.6] Whether this is the link one person claims, once.」
    pub fn for_one(&self) -> bool {
        self.code.is_some() && self.seats == Some(1)
    }

    /// 「[Fable 5.2] How many more may claim the link. A kicked one's seat stays taken.」
    pub fn seats_left(&self) -> u32 {
        let taken = u32::try_from(self.claimed.len()).unwrap_or(u32::MAX);
        self.seats.unwrap_or(0).saturating_sub(taken)
    }

    /// 「[Fable 5.2] Whether this invitation still lets this account be in: the one it」
    /// 「[Fable 5.2] named and let in, or one who claimed its link, and not kicked.」
    pub fn holds(&self, account: &str) -> bool {
        if self.kicked_at.is_some() || self.cancelled_at.is_some() {
            return false;
        }
        self.accepted_by.as_deref() == Some(account)
            || self
                .claimed
                .iter()
                .any(|c| c.account == account && c.kicked_at.is_none())
    }

    /// The account a binding is, when this invitation names it: the same
    /// provider, and the account by its id or the handle the provider vouched.
    fn names(&self, binding: &SignedBinding) -> Option<String> {
        let claim = &binding.claim;
        let handle = claim.handle.as_deref().unwrap_or_default();
        self.accounts
            .iter()
            .any(|a| {
                a.provider == claim.provider
                    && (a.account.eq_ignore_ascii_case(&claim.canonical_id)
                        || (!handle.is_empty() && a.account.eq_ignore_ascii_case(handle)))
            })
            .then(|| claim.canonical_id.clone())
    }

    /// Whether this invitation lets this binding in: open and naming it, or
    /// accepted by that very account and not kicked.
    fn lets_in(&self, binding: &SignedBinding, now: u64) -> Option<String> {
        let account = self.names(binding)?;
        match self.state(now) {
            "open" => Some(account),
            "accepted" if self.accepted_by.as_deref() == Some(account.as_str()) => Some(account),
            _ => None,
        }
    }
}

pub(crate) struct Invitations {
    at: PathBuf,
    held: Mutex<Vec<Invitation>>,
}

impl Invitations {
    pub(crate) fn load(at: &Path) -> Result<Self, String> {
        let held = match std::fs::read_to_string(at) {
            Ok(text) => text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", at.display())))
                .collect::<Result<Vec<_>, _>>()?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", at.display())),
        };
        Ok(Self {
            at: at.to_path_buf(),
            held: Mutex::new(held),
        })
    }

    fn save(&self, all: &[Invitation]) -> Result<(), String> {
        let mut text = String::new();
        for inv in all {
            text.push_str(&serde_json::to_string(inv).map_err(|e| e.to_string())?);
            text.push('\n');
        }
        let mut beside = self.at.as_os_str().to_owned();
        beside.push(".new");
        std::fs::write(&beside, text).map_err(|e| format!("{}: {e}", self.at.display()))?;
        std::fs::rename(&beside, &self.at).map_err(|e| format!("{}: {e}", self.at.display()))
    }

    /// Changes all that is held, and keeps it, or leaves it as it was.
    fn change<T>(
        &self,
        f: impl FnOnce(&mut Vec<Invitation>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut held = self.held.lock().unwrap_or_else(|p| p.into_inner());
        let mut next = held.clone();
        let out = f(&mut next)?;
        self.save(&next)?;
        *held = next;
        Ok(out)
    }

    pub(crate) fn list(&self) -> Vec<Invitation> {
        self.held.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// 「[Fable 5.2] Who joined on each of the last days: a person joined when they claimed a link,」
    /// 「[Fable 5.2] or signed in on the invitation that named them.」
    pub(crate) fn joined(&self, now: u64) -> Joined {
        let today = now / A_DAY;
        let mut joined = Joined {
            days: [0; DAYS],
            undated: 0,
        };
        let mut on = |at: u64| {
            let ago = today.saturating_sub(at / A_DAY);
            if let Some(day) = usize::try_from(ago)
                .ok()
                .and_then(|ago| (DAYS - 1).checked_sub(ago))
                .and_then(|day| joined.days.get_mut(day))
            {
                *day += 1;
            }
        };
        let mut undated = 0;
        for inv in self.held.lock().unwrap_or_else(|p| p.into_inner()).iter() {
            for claimed in &inv.claimed {
                on(claimed.at);
            }
            match (&inv.accepted_by, inv.accepted_at) {
                (Some(_), Some(at)) => on(at),
                (Some(_), None) => undated += 1,
                (None, _) => {}
            }
        }
        joined.undated = undated;
        joined
    }

    /// 「[Fable 5.2] An invitation's number: its place in the order they were made, from 1. Nothing」
    /// 「[Fable 5.2] held is ever taken out, so a number is given once.」
    pub(crate) fn number_of(&self, id: &str) -> Option<usize> {
        self.held
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .position(|inv| inv.id == id)
            .map(|place| place + 1)
    }

    /// 「[Fable 5.2] Whether any invitation still lets this account be in.」
    pub(crate) fn holds(&self, account: &str) -> bool {
        self.held
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .any(|inv| inv.holds(account))
    }

    pub(crate) fn invite(
        &self,
        by: &str,
        accounts: Vec<Account>,
        seats: Option<u32>,
        email: Option<String>,
        now: u64,
    ) -> Result<Invitation, String> {
        // "invitation link with max x who can claim"
        // 「[Fable 5.2] An invitation names the accounts it lets in, or is a link with seats.」
        let say = laye_said::governance::say;
        match seats {
            Some(0) => return Err(say("a-link-has-at-least-one-seat", &[])),
            Some(_) if !accounts.is_empty() => return Err(say("a-link-names-no-accounts", &[])),
            Some(_) => {}
            None if accounts.is_empty()
                || accounts
                    .iter()
                    .any(|a| a.provider.is_empty() || a.account.is_empty()) =>
            {
                return Err(
                    "an invitation names at least one provider and the account there".into(),
                );
            }
            None => {}
        }
        let email = email
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty());
        if email
            .as_deref()
            .is_some_and(|e| !e.contains('@') || e.chars().any(char::is_whitespace))
        {
            return Err("email is the invited person's e-mail address".into());
        }
        let linked = seats.is_some();
        let mut inv = Invitation {
            id: (0..16)
                .map(|_| format!("{:02x}", rand::random::<u8>()))
                .collect(),
            accounts,
            invited_by: by.to_string(),
            created_at: now,
            cancelled_at: None,
            accepted_by: None,
            accepted_at: None,
            kicked_at: None,
            email,
            code: seats.map(|_| {
                (0..16)
                    .map(|_| format!("{:02x}", rand::random::<u8>()))
                    .collect()
            }),
            seats,
            claimed: Vec::new(),
            number: None,
            expires_at: linked.then(|| now.saturating_add(CLAIMED_WITHIN)),
        };
        self.change(|all| {
            if linked {
                let last = all.iter().filter_map(|i| i.number).max().unwrap_or(0);
                inv.number = Some(last.saturating_add(1));
            }
            all.push(inv.clone());
            Ok(inv)
        })
    }

    /// Cancels an invitation nobody signed in on yet, or kicks the one who did.
    /// 「[Fable 5.2] A link: with an account, that one who claimed it is kicked; without,」
    /// 「[Fable 5.2] the link is closed and everyone it let in is out.」
    pub(crate) fn withdraw(
        &self,
        id: &str,
        account: Option<&str>,
        now: u64,
    ) -> Result<Invitation, String> {
        let say = laye_said::governance::say;
        self.change(|all| {
            let inv = all
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or_else(|| format!("laye holds no invitation {id}"))?;
            if let Some(account) = account {
                let named = [("account", account), ("id", id)];
                let seat = inv
                    .claimed
                    .iter_mut()
                    .find(|c| c.account == account)
                    .ok_or_else(|| say("claimed-no-seat-of-invitation", &named))?;
                if seat.kicked_at.is_some() {
                    return Err(say("is-kicked-from-invitation-already", &named));
                }
                seat.kicked_at = Some(now);
                return Ok(inv.clone());
            }
            match inv.state(now) {
                "open" | "full" | "expired" if inv.claimed.is_empty() => inv.cancelled_at = Some(now),
                "open" | "full" | "claimed" | "accepted" => inv.kicked_at = Some(now),
                state => return Err(format!("invitation {id} is {state} already")),
            }
            Ok(inv.clone())
        })
    }

    /// The account an invitation lets in among the bindings presented, which
    /// is from then on the one that invitation is for.
    /// 「[Fable 5.2] One who claimed a link before comes in by the account alone. A link's」
    /// 「[Fable 5.2] code, held by somebody new, takes a seat for the account they proved.」
    /// 「[Fable 5.2] Err is laye not keeping what it decided.」
    pub(crate) fn admit(
        &self,
        vouched: &[&SignedBinding],
        code: Option<&str>,
        now: u64,
    ) -> Result<Admitted, String> {
        let say = laye_said::governance::say;
        self.change(|all| {
            for inv in all.iter_mut() {
                for binding in vouched {
                    if let Some(account) = inv.lets_in(binding, now) {
                        if inv.accepted_by.is_none() {
                            inv.accepted_at = Some(now);
                        }
                        inv.accepted_by = Some(account.clone());
                        return Ok(Admitted::In(account));
                    }
                    if inv.holds(&binding.claim.canonical_id) {
                        return Ok(Admitted::In(binding.claim.canonical_id.clone()));
                    }
                }
            }
            let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
                return Ok(Admitted::Nobody);
            };
            let Some(inv) = all.iter_mut().find(|i| i.code.as_deref() == Some(code)) else {
                return Ok(Admitted::Refused(say("laye-holds-no-such-link", &[])));
            };
            if inv.cancelled_at.is_some() || inv.kicked_at.is_some() {
                return Ok(Admitted::Refused(say("the-link-was-withdrawn", &[])));
            }
            let Some(binding) = vouched.first() else {
                return Ok(Admitted::Refused(say(
                    "a-link-is-claimed-by-an-account",
                    &[],
                )));
            };
            let account = binding.claim.canonical_id.clone();
            if inv.claimed.iter().any(|c| c.account == account) {
                return Ok(Admitted::Refused(say(
                    "was-kicked-from-this-link",
                    &[("account", &account)],
                )));
            }
            match inv.state(now) {
                "claimed" => {
                    return Ok(Admitted::Refused(say(
                        "the-invitation-was-claimed-already",
                        &[],
                    )));
                }
                "expired" => {
                    return Ok(Admitted::Refused(say("the-invitation-expired", &[])));
                }
                _ => {}
            }
            if inv.seats_left() == 0 {
                let seats = inv.seats.unwrap_or(0).to_string();
                return Ok(Admitted::Refused(say(
                    "every-seat-of-the-link-is-taken",
                    &[("seats", &seats)],
                )));
            }
            inv.claimed.push(Claimed {
                account: account.clone(),
                at: now,
                kicked_at: None,
            });
            Ok(Admitted::In(account))
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn held(name: &str) -> Invitations {
        let at = std::env::temp_dir().join(format!("laye-week-{name}-{}", std::process::id()));
        if let Err(e) = std::fs::remove_file(&at) {
            assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
        }
        Invitations::load(&at).unwrap()
    }

    fn proven(account: &str) -> SignedBinding {
        SignedBinding {
            claim: laye_me::BindingClaim {
                peer_pubkey: [0; 32],
                provider: "github".into(),
                canonical_id: account.into(),
                handle: None,
                issued_at: 0,
            },
            signature: Vec::new(),
            signer_pubkey: [0; 32],
        }
    }

    // "It expires after a week. Always a week."
    #[test]
    fn an_invitation_is_claimed_within_a_week() {
        let all = held("expires");
        let made = 1_000;
        let inv = all.invite("root", Vec::new(), Some(1), None, made).unwrap();
        let end = made + 7 * 24 * 60 * 60;
        assert_eq!(inv.state(end - 1), "open");
        assert_eq!(inv.state(end), "expired");
        let refused = all
            .admit(&[&proven("github:1")], inv.code.as_deref(), end)
            .unwrap();
        assert_eq!(refused, Admitted::Refused("this invitation has expired".into()));
        let last = all
            .admit(&[&proven("github:1")], inv.code.as_deref(), end - 1)
            .unwrap();
        assert_eq!(last, Admitted::In("github:1".into()));
    }

    #[test]
    fn who_claimed_within_the_week_stays_in_after_it() {
        let all = held("stays");
        let inv = all.invite("root", Vec::new(), Some(1), None, 0).unwrap();
        all.admit(&[&proven("github:1")], inv.code.as_deref(), 5).unwrap();
        let later = 10 * CLAIMED_WITHIN;
        assert!(all.holds("github:1"));
        assert_eq!(all.list().first().unwrap().state(later), "claimed");
        let again = all.admit(&[&proven("github:1")], None, later).unwrap();
        assert_eq!(again, Admitted::In("github:1".into()));
    }

    #[test]
    fn a_link_for_many_expires_as_the_one_for_one_does() {
        let all = held("many");
        let inv = all.invite("root", Vec::new(), Some(3), None, 0).unwrap();
        assert_eq!(inv.state(CLAIMED_WITHIN - 1), "open");
        assert_eq!(inv.state(CLAIMED_WITHIN), "expired");
    }
}
