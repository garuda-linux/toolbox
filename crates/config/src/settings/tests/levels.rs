use super::super::{General, LogLevel, Settings};

/// `settings set log-level` takes the word the file holds.
#[test]
fn log_levels_have_the_words_of_the_file() {
    for (level, word) in [
        (LogLevel::Error, "error"),
        (LogLevel::Warn, "warn"),
        (LogLevel::Info, "info"),
        (LogLevel::Debug, "debug"),
        (LogLevel::Trace, "trace"),
    ] {
        let file: toml::Value = toml::Value::try_from(Settings {
            general: General {
                log_level: level,
                ..General::default()
            },
            ..Settings::default()
        })
        .unwrap();

        assert_eq!(file["general"]["log_level"].as_str(), Some(word));
        assert_eq!(level.into_str(), word);
        assert_eq!(word.parse(), Ok(level));
    }

    "loud".parse::<LogLevel>().unwrap_err();
}
