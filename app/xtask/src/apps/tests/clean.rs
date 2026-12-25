use toolbox_catalog::ToggleEntry;

use super::super::tasks::shipped;
use super::super::{CATEGORIES, Lists, https_url, wiki_text};
use super::app;

#[test]
fn apps_with_one_title_name_their_package() {
    let lists = Lists::new(vec![(
        CATEGORIES[0],
        vec![
            app("MkDocs", &["mkdocs"]),
            app("MkDocs", &["mkdocs-material"]),
            app("Kate", &["kate"]),
        ],
    )]);

    let dir = tempfile::tempdir().unwrap();
    lists.write(dir.path()).unwrap();
    let catalogs = shipped(dir.path()).unwrap();
    let titles: Vec<&str> = catalogs[0].1.entries().map(ToggleEntry::title).collect();
    assert_eq!(
        titles,
        ["MkDocs (mkdocs)", "MkDocs (mkdocs-material)", "Kate"]
    );
}

#[test]
fn wiki_markup_becomes_plain_text() {
    let cases = [
        ("'''Bold''' and ''italic''", "Bold and italic"),
        (
            "See [[Firefox|the browser]] or [[Chromium]].",
            "See the browser or Chromium.",
        ),
        ("[[Wikipedia:Tetris|Tetris]] clone", "Tetris clone"),
        ("Uses {{Pkg|sdl2}} and {{AUR|foo|bar}}", "Uses sdl2 and foo"),
        ("Tetris clone. Part of {{Grp|kde-games}}.", "Tetris clone."),
        ("Minesweeper, part of {{Grp|kde-games}}.", "Minesweeper."),
        (
            "Image viewer. Part of C-Suite.",
            "Image viewer. Part of C-Suite.",
        ),
        (
            "A free version is available (see [https://example.org here] for more details).",
            "A free version is available.",
        ),
        (
            "Run {{ic|foo --bar}} {{Dead link|2023|05|01}}",
            "Run foo --bar",
        ),
        ("See {{man|1|ls}} now", "See ls now"),
        ("a{{=}}b &amp; c", "a=b & c"),
        (
            "write &amp;lt;b&amp;gt; for &lt;b&gt;",
            "write &lt;b&gt; for <b>",
        ),
        (
            "Home [https://example.org the site] here",
            "Home the site here",
        ),
        (
            "Generates man pages.[https://archlinux.org/pacman/pacman.8.html].",
            "Generates man pages.",
        ),
        ("Based on the <map> tag", "Based on the <map> tag"),
        ("  many \t blanks  ", "many blanks"),
        ("A mesh VPN network ", "A mesh VPN network"),
        ("polished GTK GUI .", "polished GTK GUI."),
        ("Downloader for .nzb files", "Downloader for .nzb files"),
    ];

    for (wiki, plain) in cases {
        assert_eq!(wiki_text(wiki), plain, "{wiki}");
    }

    assert_eq!(wiki_text(&wiki_text(cases[1].0)), cases[1].1, "idempotent");
}

#[test]
fn only_the_first_https_link_is_kept() {
    assert_eq!(
        https_url("https://github.com/derf/feh https://feh.finalrewind.org"),
        Some("https://github.com/derf/feh".to_owned())
    );
    assert_eq!(https_url("http://acme.cat-v.org/"), None);
    assert_eq!(https_url(""), None);
    assert_eq!(https_url("https://user@host.org"), None);
}
