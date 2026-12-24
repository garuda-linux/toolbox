use super::Settings;

/// `None` when the text is no TOML table at all, or the defaults do not
/// serialise.
///
/// Each field is tested alone, so serde's rules apply and a new field needs no line here.
/// Fields absent from the serialised defaults, such as an unset `language`, are read from `text`.
pub(super) fn lossy(text: &str) -> Option<Settings> {
    let given: toml::Table = toml::from_str(text).ok()?;
    let mut merged = match toml::Value::try_from(Settings::default()) {
        Ok(merged) => merged,
        Err(error) => {
            tracing::warn!("the default settings do not serialise: {error}");
            return None;
        }
    };

    for (name, section) in given {
        let toml::Value::Table(fields) = section else {
            continue;
        };

        let Some(known) = merged.get_mut(&name).and_then(toml::Value::as_table_mut) else {
            continue;
        };

        for (key, value) in fields {
            if parses_alone(&name, &key, &value) {
                known.insert(key, value);
            }
        }
    }

    merged.try_into().ok()
}

fn parses_alone(section: &str, key: &str, value: &toml::Value) -> bool {
    let mut one = toml::Table::new();
    let mut fields = toml::Table::new();

    fields.insert(key.to_owned(), value.clone());
    one.insert(section.to_owned(), toml::Value::Table(fields));

    toml::Value::Table(one).try_into::<Settings>().is_ok()
}
