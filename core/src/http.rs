use crate::trouble::{Code, Trouble};
use reqwest::blocking::Client;
use std::{error::Error, time::Duration};

/// HTTP client used for every network call. Redirects are refused so that a
/// bearer token is never replayed to another host.
pub fn client() -> Result<Client, Trouble> {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| Trouble::new(Code::Inner).because(e))
}

/// Why a request came to nothing, for the log: the last cause says most, "connection refused". Never the address.
pub fn cause(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut last: &dyn Error = &error;
    while let Some(cause) = last.source() {
        last = cause;
    }
    last.to_string()
}
