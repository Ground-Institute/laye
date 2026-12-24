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
}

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

impl Invitation {
    pub fn state(&self) -> &'static str {
        if self.kicked_at.is_some() {
            "kicked"
        } else if self.cancelled_at.is_some() {
            "cancelled"
        } else if self.accepted_by.is_some() {
            "accepted"
        } else if self.code.is_some() && self.seats_left() == 0 {
            "full"
        } else {
            "open"
        }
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
    fn lets_in(&self, binding: &SignedBinding) -> Option<String> {
        let account = self.names(binding)?;
        match self.state() {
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
        let inv = Invitation {
            id: (0..16)
                .map(|_| format!("{:02x}", rand::random::<u8>()))
                .collect(),
            accounts,
            invited_by: by.to_string(),
            created_at: now,
            cancelled_at: None,
            accepted_by: None,
            kicked_at: None,
            email,
            code: seats.map(|_| {
                (0..16)
                    .map(|_| format!("{:02x}", rand::random::<u8>()))
                    .collect()
            }),
            seats,
            claimed: Vec::new(),
        };
        let kept = inv.clone();
        self.change(|all| {
            all.push(kept);
            Ok(())
        })?;
        Ok(inv)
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
            match inv.state() {
                "open" | "full" if inv.claimed.is_empty() => inv.cancelled_at = Some(now),
                "open" | "full" | "accepted" => inv.kicked_at = Some(now),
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
                    if let Some(account) = inv.lets_in(binding) {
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
