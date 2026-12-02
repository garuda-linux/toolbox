use strum::VariantArray as _;

use super::ConfigReload;

#[test]
fn kwin_is_told_by_its_reload_signal() {
    assert_eq!(
        ConfigReload::Kwin.command().to_string(),
        "dbus-send --session --type=signal /KWin org.kde.KWin.reloadConfig"
    );
}

#[test]
fn ids_round_trip() {
    for &reload in ConfigReload::VARIANTS {
        assert_eq!(reload.into_str().parse(), Ok(reload));
    }

    assert_eq!(ConfigReload::Kwin.into_str(), "kwin");
    assert_eq!(
        "plasmashell".parse::<ConfigReload>(),
        Err(strum::ParseError::VariantNotFound)
    );
}
