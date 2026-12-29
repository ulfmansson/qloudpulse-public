//! Credentials that stay valid for as long as a run needs them. STS gives a role's session an hour, and at most an hour
//! to one assumed from another role's session, while a daily run can take longer: so what signs a request asks its
//! [`Session`] each time, and the session is renewed shortly before it ends.

use super::credentials::Roles;
use crate::access::{Cause, cause};
use crate::log;
use anyhow::Result;
use aws_credential_types::Credentials;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

/// How long before they end credentials are renewed. Longer than a request and its retries take.
const RENEW_BEFORE: Duration = Duration::from_secs(5 * 60);
/// After a renewal that failed, this long passes before the next: what waited for it does not try again in turn.
const TRY_AGAIN: Duration = Duration::from_secs(5);

/// One role's credentials, or the client's own. Its clones share them, so that a role many threads read through is
/// renewed once.
#[derive(Clone)]
pub struct Session(Arc<Shared>);

struct Shared {
    source: Source,
    held: Mutex<Held>,
}

enum Source {
    /// Handed in as they are, for tests: never renewed.
    Fixed,
    /// The client's own credentials.
    Own(Arc<dyn Roles>),
    Role {
        roles: Arc<dyn Roles>,
        /// The session that assumes the role; `None`: the client's own credentials, read anew each time.
        from: Option<Session>,
        arn: String,
        external_id: Option<String>,
    },
}

struct Held {
    credentials: Credentials,
    /// When to renew them; `None` for those that never end, or do not say when.
    renew_at: Option<SystemTime>,
    /// Why the last renewal failed, until one succeeds.
    failed: Option<RenewalFailed>,
    /// The last failure that left a request without credentials.
    lost: Option<RenewalFailed>,
}

/// Credentials that ended and could not be renewed.
#[derive(Debug, Clone)]
pub struct RenewalFailed {
    /// The role that could not be assumed again, which is the hub's when a member's role waits for it; `None`: the
    /// client's own credentials.
    pub role: Option<String>,
    /// The client's own credentials assume the role, not the hub's session.
    pub own: bool,
    /// As assuming the role the first time fails.
    pub error: Arc<anyhow::Error>,
}

impl std::fmt::Display for RenewalFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.role {
            Some(role) => write!(f, "{role} could not be assumed again"),
            None => f.write_str("the AWS credentials could not be read again"),
        }
    }
}

impl std::error::Error for RenewalFailed {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        let error: &anyhow::Error = &self.error;
        Some(&**error)
    }
}

impl RenewalFailed {
    /// Waiting does not help: the sign-in has ended or the role is refused, rather than AWS not answering.
    pub fn lasting(&self) -> bool {
        cause(&self.error, self.own, None) != Cause::Unknown
    }
}

impl Held {
    fn new(credentials: Credentials, now: SystemTime) -> Held {
        // Some sources hand out credentials about to end. Half of what is left keeps them from being asked each time.
        let renew_at = credentials.expiry().map(|end| {
            let left = end.duration_since(now).unwrap_or_default();
            end - RENEW_BEFORE.min(left / 2)
        });
        Held {
            credentials,
            renew_at,
            failed: None,
            lost: None,
        }
    }
}

impl Session {
    /// The client's own credentials.
    pub(super) fn own(roles: Arc<dyn Roles>) -> Result<Session> {
        Session::open(Source::Own(roles))
    }

    /// `arn`, assumed with `from`, or with the client's own credentials.
    pub(super) fn role(
        roles: Arc<dyn Roles>,
        from: Option<Session>,
        arn: &str,
        external_id: Option<&str>,
    ) -> Result<Session> {
        Session::open(Source::Role {
            roles,
            from,
            arn: arn.to_string(),
            external_id: external_id.map(str::to_string),
        })
    }

    fn open(source: Source) -> Result<Session> {
        let credentials = source.read(&SystemTime::now)?;
        let held = Mutex::new(Held::new(credentials, SystemTime::now()));
        Ok(Session(Arc::new(Shared { source, held })))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The credentials to sign with now, renewed first when they are about to end. Who else needs them waits for that
    /// renewal, and gets what it gave. When it fails, credentials that have not ended yet are still used.
    pub fn current(&self, clock: &dyn Fn() -> SystemTime) -> Result<Credentials, RenewalFailed> {
        let mut held = self.held();
        // Once the lock is had: another thread may have spent a while renewing.
        if held.renew_at.is_some_and(|at| at <= clock()) {
            match self.0.source.read(clock) {
                Ok(credentials) => {
                    *held = Held {
                        lost: held.lost.take(),
                        ..Held::new(credentials, clock())
                    };
                    log::debug("credentials renewed", &[("role", self.0.source.name().to_string())]);
                }
                Err(e) => {
                    held.renew_at = Some(clock() + TRY_AGAIN);
                    held.failed = Some(self.0.source.failed(e));
                }
            }
        }
        match &held.failed {
            Some(failed) if held.credentials.expiry().is_some_and(|end| end <= clock()) => {
                let failed = failed.clone();
                held.lost = Some(failed.clone());
                Err(failed)
            }
            _ => Ok(held.credentials.clone()),
        }
    }

    /// Why requests went without credentials, when some did: these ended, and a renewal failed.
    pub fn lost(&self) -> Option<RenewalFailed> {
        self.held().lost.clone()
    }
}

impl Source {
    /// Asks for credentials. A role's hub session is renewed first when it is about to end.
    fn read(&self, clock: &dyn Fn() -> SystemTime) -> Result<Credentials> {
        match self {
            Source::Fixed => unreachable!("fixed credentials are never renewed"),
            Source::Own(roles) => roles.ambient(),
            Source::Role {
                roles,
                from,
                arn,
                external_id,
            } => {
                let from = from.as_ref().map(|f| f.current(clock)).transpose()?;
                roles.assume(from.as_ref(), arn, external_id.as_deref())
            }
        }
    }

    fn name(&self) -> &str {
        match self {
            Source::Role { arn, .. } => arn,
            _ => "the client's own credentials",
        }
    }

    /// What `e`, from [`Source::read`], is told as: the hub's failure when that is what it is.
    fn failed(&self, e: anyhow::Error) -> RenewalFailed {
        let (role, own) = match self {
            Source::Role { arn, from, .. } => (Some(arn.clone()), from.is_none()),
            _ => (None, true),
        };
        e.downcast::<RenewalFailed>().unwrap_or_else(|e| RenewalFailed {
            role,
            own,
            error: Arc::new(e),
        })
    }
}

/// Credentials as they are, never renewed: for tests.
impl From<Credentials> for Session {
    fn from(credentials: Credentials) -> Session {
        let held = Mutex::new(Held {
            credentials,
            renew_at: None,
            failed: None,
            lost: None,
        });
        Session(Arc::new(Shared {
            source: Source::Fixed,
            held,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::OwnCredentials;
    use crate::aws::credentials::CredentialSource;
    use anyhow::{anyhow, bail};
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicU64, Ordering};

    const HUB: &str = "arn:aws:iam::111122223333:role/qloudpulse-collect";
    const MEMBER: &str = "arn:aws:iam::444455556666:role/qloudpulse-collect";
    const OTHER: &str = "arn:aws:iam::123456789012:role/qloudpulse-collect";

    /// An STS whose sessions last an hour on a clock the test moves. The access keys count: `key1`, `key2`.
    #[derive(Clone)]
    struct Sts(Arc<State>);

    struct State {
        start: SystemTime,
        /// Minutes since `start`.
        minutes: AtomicU64,
        /// Who asked for what: the key that asked (`own`: the client's credentials), the role and the external id.
        asked: Mutex<Vec<String>>,
        /// Why the next are refused: the client's own credentials, or a role.
        own: Mutex<Option<&'static str>>,
        role: Mutex<Option<&'static str>>,
    }

    impl Sts {
        fn new() -> Sts {
            Sts(Arc::new(State {
                start: SystemTime::now(),
                minutes: AtomicU64::new(0),
                asked: Mutex::new(vec![]),
                own: Mutex::new(None),
                role: Mutex::new(None),
            }))
        }

        fn source(&self) -> CredentialSource {
            CredentialSource::from_roles(Box::new(self.clone()))
        }

        fn now(&self) -> SystemTime {
            self.0.start + Duration::from_secs(60 * self.0.minutes.load(Ordering::SeqCst))
        }

        /// The access key `session` signs with, `minutes` after the start.
        fn key(&self, session: &Session, minutes: u64) -> Result<String, RenewalFailed> {
            self.0.minutes.store(minutes, Ordering::SeqCst);
            let credentials = session.current(&|| self.now())?;
            Ok(credentials.access_key_id().to_string())
        }

        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut *self.0.asked.lock().unwrap())
        }

        fn give(&self, line: String) -> Credentials {
            // Long enough for others to come while it goes on.
            std::thread::sleep(Duration::from_millis(20));
            let mut asked = self.0.asked.lock().unwrap();
            asked.push(line);
            let n = KEYS.fetch_add(1, Ordering::SeqCst);
            let end = self.now() + Duration::from_secs(3600);
            Credentials::new(format!("key{n}"), "s", None, Some(end), "fake")
        }
    }

    static KEYS: AtomicU64 = AtomicU64::new(1);

    impl Roles for Sts {
        fn ambient(&self) -> Result<Credentials> {
            let given = self.give("own".into());
            match *self.0.own.lock().unwrap() {
                Some(why) => Err(anyhow!(why).context(OwnCredentials)),
                None => Ok(given),
            }
        }

        fn assume(&self, from: Option<&Credentials>, role_arn: &str, external_id: Option<&str>) -> Result<Credentials> {
            let by = from.map_or("own", |c| c.access_key_id());
            let given = self.give(format!("{by} {role_arn} {}", external_id.unwrap_or("-")));
            if let Some(why) = *self.0.own.lock().unwrap() {
                return Err(anyhow!(why).context(OwnCredentials));
            }
            if let Some(why) = *self.0.role.lock().unwrap() {
                bail!(why);
            }
            Ok(given)
        }
    }

    #[test]
    fn a_role_is_assumed_again_before_its_session_ends() {
        let sts = Sts::new();
        let session = sts.source().assume(MEMBER, Some("x-1")).unwrap();
        let first = sts.key(&session, 0).unwrap();
        assert_eq!(sts.key(&session, 54).unwrap(), first);
        assert_eq!(sts.asked().len(), 1, "not asked while it lasts");
        let second = sts.key(&session, 56).unwrap();
        assert_ne!(second, first, "renewed though the first had four minutes left");
        assert_eq!(sts.asked(), [format!("own {MEMBER} x-1")], "with its external id");
        // And once more, for a run of hours.
        assert_eq!(sts.key(&session, 110).unwrap(), second);
        assert_ne!(sts.key(&session, 112).unwrap(), second);
        assert!(session.lost().is_none());
    }

    #[test]
    fn the_clients_own_credentials_are_read_again() {
        let sts = Sts::new();
        let session = sts.source().ambient().unwrap();
        let first = sts.key(&session, 0).unwrap();
        assert_ne!(sts.key(&session, 56).unwrap(), first);
        assert_eq!(sts.asked(), ["own", "own"]);
    }

    /// Eight threads that read through `sessions` in turn, all at once.
    fn together(sts: &Sts, sessions: &[Session], minutes: u64) -> Vec<Result<String, RenewalFailed>> {
        let start = Barrier::new(8);
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|i| {
                    let (session, start) = (&sessions[i % sessions.len()], &start);
                    scope.spawn(move || {
                        start.wait();
                        sts.key(session, minutes)
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        })
    }

    #[test]
    fn threads_that_share_a_role_renew_it_once() {
        let sts = Sts::new();
        let session = sts.source().assume(MEMBER, None).unwrap();
        sts.asked();
        let keys: Vec<String> = together(&sts, std::slice::from_ref(&session), 56)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(sts.asked().len(), 1, "one renewal for eight threads");
        assert!(keys.iter().all(|k| *k == keys[0]), "and its answer for all: {keys:?}");
        // One that fails is not tried again by each of them either.
        *sts.0.role.lock().unwrap() = Some("AccessDenied");
        assert!(together(&sts, &[session], 130).iter().all(Result::is_err));
        assert_eq!(sts.asked().len(), 1);
    }

    #[test]
    fn the_hub_is_renewed_before_its_members_and_once() {
        let sts = Sts::new();
        let source = sts.source();
        let hub = source.assume(HUB, None).unwrap();
        let members = [MEMBER, OTHER].map(|m| source.assume_from(&hub, m, None).unwrap());
        let first = sts.key(&hub, 0).unwrap();
        assert_eq!(sts.asked()[1..], [MEMBER, OTHER].map(|m| format!("{first} {m} -")));

        assert!(together(&sts, &members, 70).iter().all(Result::is_ok));
        let asked = sts.asked();
        assert_eq!(asked[0], format!("own {HUB} -"), "the hub's session had ended too");
        let second = sts.key(&hub, 70).unwrap();
        let mut rest = asked[1..].to_vec();
        rest.sort();
        assert_eq!(
            rest,
            [OTHER, MEMBER].map(|m| format!("{second} {m} -")),
            "each member from the hub's new session"
        );
        assert!(sts.asked().is_empty());
    }

    #[test]
    fn a_renewal_that_fails_is_told_once_the_session_has_ended() {
        let sts = Sts::new();
        let source = sts.source();
        let hub = source.assume(HUB, None).unwrap();
        let member = source.assume_from(&hub, MEMBER, None).unwrap();
        let first = sts.key(&member, 0).unwrap();

        *sts.0.own.lock().unwrap() = Some("UnauthorizedException: Session token not found or invalid");
        assert_eq!(sts.key(&member, 56).unwrap(), first, "still good for four minutes");
        assert!(member.lost().is_none());
        let failed = sts.key(&member, 61).unwrap_err();
        assert!(failed.lasting());
        assert_eq!(failed.role.as_deref(), Some(HUB), "the member waits for the hub");
        assert!(failed.own, "which the client's own credentials assume");
        let words = cause(&failed.clone().into(), false, Some("acme"));
        assert_eq!(
            words,
            Cause::Own("your AWS sign-in has expired: run aws sso login --profile acme".into())
        );
        let line = format!("{:#}", anyhow::Error::from(failed));
        assert!(line.starts_with(&format!(
            "{HUB} could not be assumed again: reading AWS credentials: Unauth"
        )));

        // Signed in again while the run goes on: it goes on too, and what was missed is still told.
        *sts.0.own.lock().unwrap() = None;
        assert_ne!(sts.key(&member, 62).unwrap(), first);
        assert!(member.lost().is_some());
    }

    #[test]
    fn a_refused_renewal_and_a_network_that_is_down_are_told_apart() {
        let sts = Sts::new();
        let session = sts.source().assume(MEMBER, None).unwrap();
        *sts.0.role.lock().unwrap() = Some("dispatch failure");
        assert!(!sts.key(&session, 61).unwrap_err().lasting());
        *sts.0.role.lock().unwrap() = Some("AccessDenied");
        let refused = sts.key(&session, 62).unwrap_err();
        assert!(refused.lasting());
        assert_eq!(cause(&refused.into(), true, None), Cause::Refused);
    }

    /// `credential_process` tools keep what they hand out until it ends.
    #[test]
    fn credentials_about_to_end_are_not_asked_for_each_time() {
        let now = SystemTime::now();
        let ends_in = |s: u64| {
            let end = now + Duration::from_secs(s);
            let held = Held::new(Credentials::new("k", "s", None, Some(end), "fake"), now);
            held.renew_at.unwrap().duration_since(now).unwrap().as_secs()
        };
        assert_eq!((ends_in(3600), ends_in(240), ends_in(0)), (3300, 120, 0));
        let endless = Held::new(Credentials::new("k", "s", None, None, "fake"), now);
        assert!(endless.renew_at.is_none());
    }
}
