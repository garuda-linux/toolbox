//! A GET that sends back what the server said of the last copy, so an
//! unchanged resource costs a `304` instead of its whole body.

use serde::{Deserialize, Serialize};
use ureq::http::{HeaderMap, HeaderName, StatusCode, header};

use crate::{Answer, Https, RequestError};

/// A validator longer than this is no `ETag` or date and is not kept.
const MAX_VALIDATOR_BYTES: usize = 256;

/// What the last download's answer said of its copy, sent back so the
/// server can answer "not modified" instead of the whole body.
///
/// Decoding refuses a value no server sends, so a broken stored copy
/// never becomes a header that fails every request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawValidators")]
pub struct Validators {
    /// `ETag`, sent back as `If-None-Match`.
    pub etag: Option<String>,
    /// `Last-Modified`, sent back as `If-Modified-Since`.
    pub last_modified: Option<String>,
}

#[derive(Deserialize)]
struct RawValidators {
    etag: Option<String>,
    last_modified: Option<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("a stored validator is no short visible ASCII")]
struct InvalidValidatorError;

/// The server's answer to a conditional GET.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conditional<B> {
    /// 304: the copy the validators came from is current.
    NotModified,
    /// 200 with a new body and what to send back next time.
    Fresh { body: B, validators: Validators },
}

impl<B> Conditional<B> {
    /// # Errors
    ///
    /// The error of `read`, which turns a new body into what the caller
    /// needs.
    pub fn try_map<T, E>(self, read: impl FnOnce(B) -> Result<T, E>) -> Result<Conditional<T>, E> {
        Ok(match self {
            Self::NotModified => Conditional::NotModified,
            Self::Fresh { body, validators } => Conditional::Fresh {
                body: read(body)?,
                validators,
            },
        })
    }
}

impl Https {
    /// Empty `validators` ask for the whole body.
    ///
    /// # Errors
    ///
    /// [`RequestError`] when the server gave no usable answer. Any status
    /// but 200 and 304 is [`RequestError::Status`], a redirect too.
    pub fn conditional_get(
        &self,
        url: &str,
        validators: &Validators,
    ) -> Result<Conditional<Answer>, RequestError> {
        let mut headers = Vec::new();
        if let Some(etag) = &validators.etag {
            headers.push((header::IF_NONE_MATCH, etag.as_str()));
        }

        if let Some(date) = &validators.last_modified {
            headers.push((header::IF_MODIFIED_SINCE, date.as_str()));
        }

        let answer = match self.get(url, &headers) {
            Ok(answer) => answer,
            Err(RequestError::Status(304)) => return Ok(Conditional::NotModified),
            Err(error) => return Err(error),
        };

        if answer.status() != StatusCode::OK {
            return Err(RequestError::Status(answer.status().as_u16()));
        }

        let answered = Validators {
            etag: validator(answer.headers(), header::ETAG),
            last_modified: validator(answer.headers(), header::LAST_MODIFIED),
        };

        Ok(Conditional::Fresh {
            body: answer,
            validators: answered,
        })
    }
}

impl TryFrom<RawValidators> for Validators {
    type Error = InvalidValidatorError;

    fn try_from(raw: RawValidators) -> Result<Self, Self::Error> {
        if [&raw.etag, &raw.last_modified]
            .into_iter()
            .flatten()
            .all(|value| is_validator(value))
        {
            Ok(Self {
                etag: raw.etag,
                last_modified: raw.last_modified,
            })
        } else {
            Err(InvalidValidatorError)
        }
    }
}

fn validator(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .filter(|value| is_validator(value))
        .map(str::to_owned)
}

/// Short visible ASCII, as validators are.
fn is_validator(value: &str) -> bool {
    value.len() <= MAX_VALIDATOR_BYTES
        && value
            .chars()
            .all(|character| character.is_ascii_graphic() || character == ' ')
}
