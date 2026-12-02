//! The one way the app talks HTTPS: blocking ureq with rustls, checked
//! against the system's certificates. Every agent talks to its one host,
//! refuses plain HTTP and every redirect, gives up after a global timeout
//! and reads no more than its cap. A caller picks the host, the timeout,
//! the cap and the user agent.
//!
//! [`Clock`] and [`Validators`] live here too, so every cache of a
//! download reads the time and asks again the same way.

mod answer;
mod attempt;
mod conditional;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use answer::Answer;
pub use attempt::{Attempt, due, next_attempt};
pub use conditional::{Conditional, Validators};
/// The client's own error, the source of [`RequestError::NoAnswer`] and
/// [`RequestError::Unreadable`].
pub use ureq::Error as ClientError;
use ureq::config::Config;
pub use ureq::http;
use ureq::http::uri::InvalidUri;
use ureq::http::{HeaderName, Response, Uri};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body, RequestBuilder};

/// The only port an agent reaches.
const HTTPS_PORT: u16 = 443;

/// Plain and generic: a server learns the program, nothing of the user.
/// The crates share the workspace version, so this one is the app's.
pub const USER_AGENT: &str = concat!("garuda-toolbox/", env!("CARGO_PKG_VERSION"));

/// What sets one caller's agent apart from another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The one server this agent talks to. A URL of another is refused
    /// before any connection.
    pub host: &'static str,
    /// For the whole request, from the connection to the last byte read.
    pub timeout: Duration,
    /// Past this the body is refused instead of read on.
    pub max_body_bytes: u64,
}

/// Why a request got no answer to read. The words are the HTTP client's,
/// for the log and a message's details. Never a part of an answer.
///
/// Two are equal when of one kind with the same host or status. The
/// client's errors have no equality of their own, so two of one such kind
/// count as equal. They are shared so the error stays `Clone`.
#[derive(Clone, Debug, thiserror::Error)]
pub enum RequestError {
    /// The server was not reached or did not answer in time: no network,
    /// DNS, TLS, a timeout, plain HTTP. The news feed puts a body past its
    /// cap here too.
    #[error("{0}")]
    NoAnswer(#[source] Arc<ureq::Error>),
    /// A URL the code names that does not parse, refused before any
    /// connection.
    #[error("the URL is invalid: {0}")]
    InvalidUrl(#[source] Arc<InvalidUri>),
    /// A URL of another host or port than the agent's, refused before any
    /// connection.
    #[error("{0} is not on the one host of this agent")]
    OtherHost(String),
    /// Any status but 2xx: a redirect and `304 Not Modified` too.
    #[error("the server answered with status {0}")]
    Status(u16),
    /// The answer could not be read, or it is larger than allowed.
    #[error("the answer could not be read: {0}")]
    Unreadable(#[source] Arc<ureq::Error>),
}

impl PartialEq for RequestError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::OtherHost(one), Self::OtherHost(two)) => one == two,
            (Self::Status(one), Self::Status(two)) => one == two,
            (Self::NoAnswer(_), Self::NoAnswer(_))
            | (Self::InvalidUrl(_), Self::InvalidUrl(_))
            | (Self::Unreadable(_), Self::Unreadable(_)) => true,
            _ => false,
        }
    }
}

impl Eq for RequestError {}

/// Answers what time it is, in seconds since the epoch.
pub trait Clock: Send + Sync {
    fn now(&self) -> i64;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

/// Blocks while a request runs, so call it off the GUI thread.
#[derive(Debug)]
pub struct Https {
    agent: Agent,
    host: &'static str,
    max_body_bytes: u64,
}

impl Https {
    #[must_use = "the agent does nothing until a request is sent"]
    pub fn new(rules: &Rules) -> Self {
        Self {
            agent: config(rules).new_agent(),
            host: rules.host,
            max_body_bytes: rules.max_body_bytes,
        }
    }

    /// Lets tests answer with statuses no real server sends on demand.
    #[cfg(test)]
    fn with_connector(
        rules: &Rules,
        connector: impl ureq::unversioned::transport::Connector,
    ) -> Self {
        Self {
            agent: Agent::with_parts(
                config(rules),
                connector,
                ureq::unversioned::resolver::DefaultResolver::default(),
            ),
            host: rules.host,
            max_body_bytes: rules.max_body_bytes,
        }
    }

    /// # Errors
    ///
    /// [`RequestError`] when the URL is of another host, the server was
    /// not reached or sent a status other than 2xx.
    pub fn get(&self, url: &str, headers: &[(HeaderName, &str)]) -> Result<Answer, RequestError> {
        self.check_host(url)?;
        let request = with_headers(self.agent.get(url), headers);

        answered(request.call()).map(|response| Answer::new(response, self.max_body_bytes))
    }

    /// # Errors
    ///
    /// [`RequestError`] when the URL is of another host, the server was
    /// not reached or sent a status other than 2xx.
    pub fn post(
        &self,
        url: &str,
        headers: &[(HeaderName, &str)],
        body: &str,
    ) -> Result<Answer, RequestError> {
        self.check_host(url)?;
        let request = with_headers(self.agent.post(url), headers);

        answered(request.send(body)).map(|response| Answer::new(response, self.max_body_bytes))
    }

    /// Every address is a constant, so another host is a mistake in the
    /// code. It is refused rather than reached.
    fn check_host(&self, url: &str) -> Result<(), RequestError> {
        let uri: Uri = url
            .parse()
            .map_err(|error: InvalidUri| RequestError::InvalidUrl(Arc::new(error)))?;

        let host = uri
            .host()
            .is_some_and(|host| host.eq_ignore_ascii_case(self.host));

        let port = uri.port_u16().is_none_or(|port| port == HTTPS_PORT);

        if host && port {
            Ok(())
        } else {
            Err(RequestError::OtherHost(url.to_owned()))
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
            })
    }
}

fn config(rules: &Rules) -> Config {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();

    Agent::config_builder()
        .https_only(true)
        // A redirect could reach a server the user was not told about.
        .max_redirects(0)
        .timeout_global(Some(rules.timeout))
        .tls_config(tls)
        .user_agent(USER_AGENT)
        .build()
}

fn with_headers<B>(
    mut request: RequestBuilder<B>,
    headers: &[(HeaderName, &str)],
) -> RequestBuilder<B> {
    for (name, value) in headers {
        request = request.header(name, *value);
    }

    request
}

/// ureq returns a 3xx as an answer when it follows no redirect, so only 2xx counts as success.
fn answered(result: Result<Response<Body>, ureq::Error>) -> Result<Response<Body>, RequestError> {
    let response = result.map_err(from_call)?;
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(RequestError::Status(response.status().as_u16()))
    }
}

/// ureq reports a status as an error, which still means the server answered.
fn from_call(error: ureq::Error) -> RequestError {
    if let ureq::Error::StatusCode(status) = error {
        RequestError::Status(status)
    } else {
        RequestError::NoAnswer(Arc::new(error))
    }
}
