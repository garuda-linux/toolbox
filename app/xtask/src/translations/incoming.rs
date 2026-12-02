//! An incoming translation from Transifex, held against its English
//! source: screened, parsed and checked for variables English lacks.

use serde_json::Value as Json;

use super::model::{Choice, Part, Plural, Value};
use super::{icu, screen};

/// The incoming translation in the source's shape, `None` when it has
/// none.
pub(super) fn translation(
    source: &Value,
    incoming: Option<&Json>,
) -> Option<Result<Value, String>> {
    let incoming = incoming?;

    let value = match source {
        Value::Plain(_) => {
            let text = incoming.get("string")?.as_str()?;
            screen::screened(text)
                .map_err(|hidden| hidden.to_string())
                .and_then(icu::parse)
                .map(Value::Plain)
        }
        Value::Choice(Choice {
            var,
            default,
            variants,
        }) => variants
            .iter()
            .map(|(key, _)| {
                let text = incoming.get(key)?.get("string")?.as_str()?;
                Some(
                    screen::screened(text)
                        .map_err(|hidden| hidden.to_string())
                        .and_then(icu::parse)
                        .map(|parts| (key.clone(), parts)),
                )
            })
            .collect::<Option<Result<Vec<_>, String>>>()?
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

        foreign.map_or(Ok(value), |name| {
            Err(format!(
                "uses `{name}`, which the English text does not have"
            ))
        })
    }))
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
