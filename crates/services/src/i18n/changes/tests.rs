use strum::{IntoEnumIterator as _, VariantArray as _};
use toolbox_core::{Summary, SummaryCode};
use toolbox_plan::DnsProvider;

use super::sentence_in;
use crate::i18n::available;

/// Every code the core can name has its sentence, so no change shows as
/// its bare Fluent id.
#[test]
fn every_change_code_has_a_sentence_in_every_language() {
    for language in available() {
        for code in SummaryCode::iter() {
            let summary = Summary::pair(code, "first", "second");
            let id = format!("change-{}", code.as_str());
            assert_ne!(sentence_in(&language, &summary), id, "{id} in {language}");
        }
    }
}

/// A home switch is named by its entry in the reader's language, and by
/// its file where no catalog has the entry.
#[test]
fn a_home_switch_is_named_by_its_entry() {
    let summary = |entry: &str| {
        Summary::of(SummaryCode::UserConfigOn, "~/.config/wireplumber/x.conf")
            .of_entry(toolbox_plan::EntryId::new(entry).unwrap())
    };

    let german = "de-DE".parse().unwrap();

    assert_eq!(
        sentence_in(&crate::i18n::FALLBACK, &summary("audio-no-suspend")),
        "Turn on Audio no-suspend"
    );
    assert_eq!(
        sentence_in(&german, &summary("audio-no-suspend")),
        sentence_in(
            &german,
            &Summary::of(SummaryCode::UserConfigOn, "Audio ohne Leerlaufabschaltung")
        )
    );
    assert_eq!(
        sentence_in(&crate::i18n::FALLBACK, &summary("gone")),
        "Turn on ~/.config/wireplumber/x.conf"
    );
}

/// A provider is called by its name, not by the word the settings use.
#[test]
fn a_dns_provider_is_called_by_its_name() {
    let sentence = |provider: DnsProvider| {
        let summary = Summary::of(SummaryCode::Dns, provider.into_str());
        sentence_in(&crate::i18n::FALLBACK, &summary)
    };

    let sentences: Vec<String> = DnsProvider::VARIANTS
        .iter()
        .copied()
        .map(sentence)
        .collect();

    assert_eq!(
        sentences,
        [
            "Look up names through the servers of your network",
            "Look up names through Google",
            "Look up names through Cloudflare",
            "Look up names through Quad9",
        ]
    );
}
