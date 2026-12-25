//! A session with a cloud. Every request carries an access token, and those end soon: one that is refused is renewed, and the request sent once
//! more. A cloud that has too much to do is left alone for a moment and asked again. Where the tokens come from is the affair of `Access`.
use crate::{
    http,
    partner::Kind,
    trouble::{Code, Trouble},
};
use rand::Rng;
use reqwest::{
    blocking::{Client, RequestBuilder, Response},
    StatusCode,
};
use serde_json::Value;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

/// An access token is renewed this long before it expires.
const TOKEN_MARGIN: Duration = Duration::from_secs(300);
/// A cloud that is busy is asked again so many times,
const REPEATS: u32 = 3;
/// after this pause, and twice as long each time: about eight seconds in all.
pub(crate) const BUSY_PAUSE: Duration = Duration::from_secs(1);

/// Where access tokens come from. On Android with the services of Google it is the system that has them.
pub trait Access: Send + Sync {
    /// The token for the next request. `refused` is one that the cloud has just answered with 401, it is not given again. `SignedOut` when
    /// only a new sign-in helps.
    fn token(&self, refused: Option<&str>) -> Result<String, Trouble>;
}

/// Who gives out the tokens of a cloud, and by what it knows this program.
#[derive(Clone)]
pub(crate) struct Service {
    pub cloud: Kind,
    pub address: String,
    pub client_id: String,
    /// Google wants to hear it even from a program that cannot keep it; Dropbox has none for ours.
    pub client_secret: Option<String>,
}

/// A no of such a service.
pub(crate) struct No {
    pub status: u16,
    /// Its name, such as "invalid_grant".
    pub error: String,
    /// The same for the log.
    pub detail: String,
}

impl Service {
    /// How long an access token works when the service does not say, in seconds.
    fn lifetime(&self) -> u64 {
        match self.cloud {
            Kind::Dropbox => 14_400,
            Kind::Drive => 3_600,
        }
    }

    /// Asks for tokens. A no is an answer too; an error is what lies in between, a network or a service in trouble.
    pub fn ask(&self, client: &Client, form: &[(&str, &str)]) -> Result<Result<Value, No>, Trouble> {
        let mut whole = vec![("client_id", self.client_id.as_str())];
        whole.extend(self.client_secret.as_deref().map(|secret| ("client_secret", secret)));
        whole.extend(form);
        let reply = reach(self.cloud, client.post(&self.address).form(&whole))?;
        let status = reply.status();
        if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
            return Err(self.cloud.trouble(Code::Busy).with("status", status.as_u16()).because("no tokens just now"));
        }
        if status.is_success() {
            return Ok(Ok(json(self.cloud, reply)?));
        }
        let said: Value = reply.json().unwrap_or_default();
        let error = said["error"].as_str().unwrap_or("no reason").to_owned();
        let detail = match said["error_description"].as_str() {
            Some(more) => format!("{error}: {}", more.chars().take(240).collect::<String>()),
            None => error.clone(),
        };
        Ok(Err(No { status: status.as_u16(), error, detail }))
    }

    /// What a no to the renewal of a token means.
    fn not_renewed(&self, no: No) -> Trouble {
        let code = match (self.cloud, no.error.as_str()) {
            (Kind::Dropbox, _) if matches!(no.status, 400 | 401) => Code::SignedOut,
            // Trouble at Dropbox itself: signing in anew would not help, and would fail too.
            (Kind::Dropbox, _) => Code::Busy,
            (Kind::Drive, "invalid_grant") => Code::SignedOut,
            (Kind::Drive, "admin_policy_enforced") => Code::NoRight,
            // A program built with a wrong name or without its secret: nobody can sign in with that one.
            (Kind::Drive, _) => Code::CloudRefused,
        };
        self.cloud.trouble(code).with("status", no.status).because(no.detail)
    }
}

/// An access token and the time it is good for, by the wall clock: a monotonic
/// clock stands still while an Android device sleeps.
struct Token {
    access: String,
    issued: SystemTime,
    renew_at: SystemTime,
}

impl Token {
    fn new(access: String, issued: SystemTime, lifetime: Duration) -> Self {
        let margin = TOKEN_MARGIN.min(lifetime / 2);
        Self { access, issued, renew_at: issued + (lifetime - margin) }
    }

    /// A clock set back to before the token was issued says nothing about its
    /// age, so such a token is not trusted either.
    fn fresh(&self, now: SystemTime) -> bool {
        (self.issued..self.renew_at).contains(&now)
    }
}

/// Makes access tokens out of the refresh token of a sign-in. The first one is asked for with the first request, so there is a session also
/// without a network.
pub(crate) struct Renewing {
    client: Client,
    service: Service,
    refresh_token: String,
    token: Mutex<Option<Token>>,
}

impl Renewing {
    pub fn new(service: Service, refresh_token: &str) -> Result<Self, Trouble> {
        Ok(Self { client: http::client()?, service, refresh_token: refresh_token.to_owned(), token: Mutex::new(None) })
    }

    fn renew(&self) -> Result<Token, Trouble> {
        // Taken before the request: the token cannot be older than this.
        let issued = SystemTime::now();
        let form = [("grant_type", "refresh_token"), ("refresh_token", self.refresh_token.as_str())];
        let reply = self.service.ask(&self.client, &form)?.map_err(|no| self.service.not_renewed(no))?;
        let Some(access) = reply["access_token"].as_str() else {
            return Err(self.service.cloud.trouble(Code::Strange).because("no access token"));
        };
        let most = self.service.lifetime();
        let lifetime = reply["expires_in"].as_u64().unwrap_or(most).min(most);
        Ok(Token::new(access.to_owned(), issued, Duration::from_secs(lifetime)))
    }
}

impl Access for Renewing {
    /// The lock is held during the renewal, so threads refused together renew only once: the later ones find another token than the one that
    /// failed them.
    fn token(&self, refused: Option<&str>) -> Result<String, Trouble> {
        let mut kept = self.token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let good = |token: &&Token| match refused {
            Some(refused) => token.access != refused,
            None => token.fresh(SystemTime::now()),
        };
        if let Some(token) = kept.as_ref().filter(good) {
            return Ok(token.access.clone());
        }
        let token = self.renew()?;
        let access = token.access.clone();
        *kept = Some(token);
        Ok(access)
    }
}

pub(crate) struct Session {
    pub cloud: Kind,
    pub client: Client,
    access: Arc<dyn Access>,
    /// What a no of this cloud means.
    refusal: fn(Response) -> Trouble,
    /// See `BUSY_PAUSE`; a stand-in needs none of that length.
    pub pause: Duration,
}

impl Session {
    pub fn new(cloud: Kind, access: Arc<dyn Access>, refusal: fn(Response) -> Trouble, pause: Duration) -> Result<Self, Trouble> {
        Ok(Self { cloud, client: http::client()?, access, refusal, pause })
    }

    /// Asks for an access token without any request that needs one.
    pub fn enter(&self) -> Result<(), Trouble> {
        self.access.token(None).map(drop)
    }

    /// Sends a request with a valid access token. A 401 renews the token and repeats the request once.
    pub fn send(&self, request: RequestBuilder) -> Result<Response, Trouble> {
        // Bodies are shared between the copies, a big book is not duplicated.
        let again = request.try_clone();
        let token = self.access.token(None)?;
        let response = reach(self.cloud, request.bearer_auth(&token))?;
        match again {
            Some(again) if response.status() == StatusCode::UNAUTHORIZED => {
                let token = self.access.token(Some(&token))?;
                reach(self.cloud, again.bearer_auth(token))
            }
            _ => Ok(response),
        }
    }

    /// `send` for requests that may be repeated: while the cloud is busy it waits and asks again. `fine` are statuses that are an answer here
    /// and no refusal.
    pub fn ask(&self, request: RequestBuilder, fine: &[u16]) -> Result<Response, Trouble> {
        let (mut request, mut turn) = (request, 0);
        loop {
            let again = request.try_clone();
            let reply = self.send(request)?;
            if reply.status().is_success() || fine.contains(&reply.status().as_u16()) {
                return Ok(reply);
            }
            let trouble = self.refused(reply);
            match again {
                Some(again) if trouble.code == Code::Busy && turn < REPEATS => request = again,
                _ => return Err(trouble),
            }
            rest(self.pause * (1 << turn), &mut || true);
            turn += 1;
        }
    }

    /// Why the cloud said no.
    pub fn refused(&self, reply: Response) -> Trouble {
        (self.refusal)(reply)
    }
}

/// Waits so long and up to a quarter longer by chance, so that devices that were refused together do not come back together. False as soon as
/// `still` says that nobody waits any more.
pub(crate) fn rest(wait: Duration, still: &mut dyn FnMut() -> bool) -> bool {
    let mut left = wait + wait.mul_f64(rand::thread_rng().gen_range(0. ..0.25));
    while !left.is_zero() {
        if !still() {
            return false;
        }
        let piece = left.min(Duration::from_millis(100));
        std::thread::sleep(piece);
        left -= piece;
    }
    still()
}

/// Sends a request. Why it did not get through (no network, a time-out, a hotel
/// Wi-Fi that wants a sign-in) and the address say nothing to a reader.
pub(crate) fn reach(cloud: Kind, request: RequestBuilder) -> Result<Response, Trouble> {
    request.send().map_err(|e| {
        let code = match () {
            _ if e.is_builder() => Code::Inner,
            _ if e.is_timeout() && !e.is_connect() => Code::Late,
            _ => Code::Offline,
        };
        cloud.trouble(code).because(cause(&e.without_url()))
    })
}

/// The deepest reason of an error: what lies above it only says that a request failed.
fn cause(error: &dyn std::error::Error) -> String {
    let mut deepest = error;
    while let Some(source) = deepest.source() {
        deepest = source;
    }
    deepest.to_string()
}

/// The answer to a request as what it should be.
pub(crate) fn json<T: serde::de::DeserializeOwned>(cloud: Kind, reply: Response) -> Result<T, Trouble> {
    let bytes = reply.bytes().map_err(|e| cloud.trouble(Code::BrokenOff).because(cause(&e.without_url())))?;
    serde_json::from_slice(&bytes).map_err(|e| cloud.trouble(Code::Strange).because(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_good_only_between_its_issue_and_a_while_before_its_end() {
        let issued = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let token = Token::new("a".into(), issued, Duration::from_secs(3_600));
        assert!(token.fresh(issued) && token.fresh(issued + Duration::from_secs(3_299)));
        assert!(!token.fresh(issued + Duration::from_secs(3_300)));
        // The clock was set back: the age of the token is unknown.
        assert!(!token.fresh(issued - Duration::from_secs(1)));
        // A short life still leaves time to use the token.
        let short = Token::new("a".into(), issued, Duration::from_secs(60));
        assert!(short.fresh(issued + Duration::from_secs(29)) && !short.fresh(issued + Duration::from_secs(30)));
    }

    #[test]
    fn only_the_end_of_a_sign_in_asks_for_a_new_one() {
        let meant = |cloud: Kind, status: u16, error: &str| {
            let service = Service { cloud, address: String::new(), client_id: String::new(), client_secret: None };
            service.not_renewed(No { status, error: error.into(), detail: error.into() }).code
        };
        assert_eq!(meant(Kind::Drive, 400, "invalid_grant"), Code::SignedOut);
        assert_eq!(meant(Kind::Drive, 400, "invalid_request"), Code::CloudRefused);
        assert_eq!(meant(Kind::Drive, 401, "invalid_client"), Code::CloudRefused);
        assert_eq!(meant(Kind::Drive, 400, "admin_policy_enforced"), Code::NoRight);
        assert_eq!(meant(Kind::Dropbox, 400, "invalid_grant"), Code::SignedOut);
        assert_eq!(meant(Kind::Dropbox, 401, "no reason"), Code::SignedOut);
        assert_eq!(meant(Kind::Dropbox, 409, "no reason"), Code::Busy);
    }

    #[test]
    fn a_wait_ends_when_nobody_waits_any_more() {
        let mut asked = 0;
        let begun = std::time::Instant::now();
        let still = rest(Duration::from_secs(60), &mut || {
            asked += 1;
            asked < 3
        });
        assert!(!still && asked == 3 && begun.elapsed() < Duration::from_secs(5));
        assert!(rest(Duration::ZERO, &mut || true));
    }
}
