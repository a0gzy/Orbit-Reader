use reqwest::blocking::Client;
use std::time::Duration;

/// HTTP client used for every network call. Redirects are refused so that a
/// bearer token is never replayed to another host.
pub fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())
}
