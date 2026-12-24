//! An incoming translation from Transifex, held against its English
//! source: screened, parsed and checked for variables English lacks.

use serde_json::Value as Json;

use super::icu::{self, IcuError};
use super::model::{Choice, Part, Plural, Value};
use super::screen::{self, HiddenCharError};

/// Why a translation stays out of its Fluent file.
#[derive(Debug, thiserror::Error)]
pub(super) enum RefusedError {
    #[error(transparent)]
    HiddenChar(#[from] HiddenCharError),
    #[error(transparent)]
    Icu(#[from] IcuError),
    #[error("uses `{0}`, which the English text does not have")]
    UnknownVariable(String),
}

/// The incoming translation in the source's shape, `None` when it has
/// none.
pub(super) fn translation(
    source: &Value,
    incoming: Option<&Json>,
) -> Option<Result<Value, RefusedError>> {
    let incoming = incoming?;

    let value = match source {
        Value::Plain(_) => read(incoming)?.map(Value::Plain),
        Value::Choice(Choice {
            var,
            default,
            variants,
        }) => variants
            .iter()
            .map(|(key, _)| Some(read(incoming.get(key)?)?.map(|parts| (key.clone(), parts))))
            .collect::<Option<Result<Vec<_>, RefusedError>>>()?
            .map(|variants| {
                Value::Choice(Choice {
                    var: var.clone(),
                    default: default.clone(),
                    variants,
                })
            }),
    };

    Some(value.and_then(|value| {
        let allowed = variables(source);
        let foreign = variables(&value)
            .into_iter()
            .find(|name| !allowed.contains(name));

        foreign.map_or(Ok(value), |name| Err(RefusedError::UnknownVariable(name)))
    }))
}

/// The parts of `entry`'s text, `None` when it has no text.
fn read(entry: &Json) -> Option<Result<Vec<Part>, RefusedError>> {
    let text = entry.get("string")?.as_str()?;

    Some(
        screen::screened(text)
            .map_err(RefusedError::from)
            .and_then(|text| Ok(icu::parse(text)?)),
    )
}

fn variables(value: &Value) -> Vec<String> {
    let mut found = Vec::new();

    match value {
        Value::Plain(parts) => collect_variables(parts, &mut found),
        Value::Choice(Choice {
            var,
            default: _,
            variants,
        }) => {
            found.push(var.clone());
            for (_, branch) in variants {
                collect_variables(branch, &mut found);
            }
        }
    }

    found
}

fn collect_variables(parts: &[Part], found: &mut Vec<String>) {
    for part in parts {
        match part {
            Part::Text(_) => {}
            Part::Var(name) => found.push(name.clone()),
            Part::Plural(Plural { var, variants }) => {
                found.push(var.clone());
                for (_, branch) in variants {
                    collect_variables(branch, found);
                }
            }
        }
    }
}
