use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use toolbox_catalog::{CatalogError, Check, RuleError, ToggleCatalog};
use toolbox_plan::{
    ConfigWord, GroupName, HomePath, InvalidConfigFilePathError, InvalidConfigTextError,
    InvalidConfigWordError, InvalidHomePathError, InvalidNameError, InvalidPathShapeError,
    InvalidRgbError, NameKind, PackageName, Reason, UnitName, UserConfigEdit,
};

use super::{file, problem_text};
use crate::i18n::set_language;

/// The prefixes of the ids a missing text would show instead of its words.
const RAW_ID_PREFIXES: [&str; 5] = [
    "catalog-problem-",
    "catalog-check-",
    "catalog-error-",
    "name-kind-",
    "name-reason-",
];

fn checks_of_every_kind() -> Vec<Check> {
    vec![
        Check::Package(PackageName::new("linux").expect("a package name")),
        Check::Service(UnitName::new("cups.service").expect("a unit name")),
        Check::UserService(UnitName::new("pipewire.service").expect("a unit name")),
        Check::Group(GroupName::new("wheel").expect("a group name")),
        Check::UserConfig(UserConfigEdit::JsonFlag {
            path: HomePath::new(".config/kdeglobals.json").expect("a home path"),
            key: ConfigWord::new("flag").expect("a config word"),
        }),
    ]
}

fn plain_problems() -> Vec<RuleError> {
    let mut all = vec![
        RuleError::BadId,
        RuleError::DuplicateId,
        RuleError::EmptyName,
    ];

    all.extend(vec![
        RuleError::EmptyTitle,
        RuleError::EmptyDescription,
        RuleError::EmptyIcon,
    ]);
    all.extend(vec![
        RuleError::NoEntries,
        RuleError::EmptyRequirement,
        RuleError::RequiresItself,
    ]);
    all.extend(vec![
        RuleError::NoFiles,
        RuleError::ReadOnlyHome,
        RuleError::EmptyContent,
    ]);
    all.extend(vec![
        RuleError::ReloadWithoutUserConfig,
        RuleError::RestartWithoutUserConfig,
    ]);
    all.extend(vec![
        RuleError::EmptyDesktop,
        RuleError::AlsoWithoutPackage,
        RuleError::EmptyAlso,
    ]);
    all.extend(vec![
        RuleError::EmptyConflicts,
        RuleError::ConflictsItself,
        RuleError::EmptyLicence,
    ]);

    all
}

fn valued_problems() -> Vec<RuleError> {
    let mut all = vec![
        RuleError::DuplicatePath("/etc/x".to_owned()),
        RuleError::AdminGroup("wheel".to_owned()),
        RuleError::HiddenCharacter("a\u{202e}b".to_owned()),
    ];

    all.push(RuleError::UnknownRequirement("cups".to_owned()));
    all.push(RuleError::RequirementRepeats("cups".to_owned()));
    all.push(RuleError::RequirementCycle(vec![
        "a".to_owned(),
        "b".to_owned(),
    ]));
    all.push(RuleError::OutsideSkel("etc/x".to_owned()));
    all.push(RuleError::ParentComponent("../x".to_owned()));
    all.push(RuleError::NotWritable("/etc/x".to_owned()));
    all.push(RuleError::ReadOnlyWritable("/etc/y".to_owned()));
    all.push(RuleError::UnknownReload("plasma".to_owned()));
    all.push(RuleError::RestartRepeats("x.service".to_owned()));
    all.push(RuleError::AlsoRepeats("vim".to_owned()));
    all.push(RuleError::ConflictRepeats("a".to_owned()));
    all.push(RuleError::UnknownConflict("b".to_owned()));
    all.push(RuleError::ConflictsRequirement("c".to_owned()));
    all.push(RuleError::BadIcon("a/b".to_owned()));
    all.push(RuleError::MissingIcon("x.png".to_owned()));
    all.push(RuleError::BadGlyph("Bad".to_owned()));
    all.push(RuleError::ProtectedAlso("linux".to_owned()));
    all.push(RuleError::BadUrl("http://x".to_owned()));
    all.push(RuleError::AnsiCount(3));
    all.push(RuleError::BadColour(InvalidRgbError("red".to_owned())));

    all
}

fn wrapped_problems() -> Vec<RuleError> {
    vec![
        RuleError::BadName(InvalidNameError::new(
            NameKind::Package,
            "a b",
            Reason::InvalidCharacter(' '),
        )),
        RuleError::BadHomePath(InvalidHomePathError::Shape(InvalidPathShapeError::Empty)),
        RuleError::BadHomePath(InvalidHomePathError::Shape(
            InvalidPathShapeError::TooLong { max: 1024 },
        )),
        RuleError::BadHomePath(InvalidHomePathError::Absolute("/etc".to_owned())),
        RuleError::BadHomePath(InvalidHomePathError::Shape(
            InvalidPathShapeError::InvalidCharacter('\n'),
        )),
        RuleError::BadHomePath(InvalidHomePathError::Shape(
            InvalidPathShapeError::InvalidComponent("a/../b".to_owned()),
        )),
        RuleError::BadConfigWord(InvalidConfigWordError::Empty),
        RuleError::BadConfigWord(InvalidConfigWordError::TooLong { max: 255 }),
        RuleError::BadConfigWord(InvalidConfigWordError::InvalidCharacter('\t')),
        RuleError::BadConfigWord(InvalidConfigWordError::Padded(" a".to_owned())),
        RuleError::BadConfigText(InvalidConfigTextError::TooLarge { max: 1 }),
        RuleError::BadConfigText(InvalidConfigTextError::NotText),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Shape(
            InvalidPathShapeError::Empty,
        )),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Shape(
            InvalidPathShapeError::TooLong { max: 4096 },
        )),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Relative("etc".to_owned())),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Shape(
            InvalidPathShapeError::InvalidCharacter('\0'),
        )),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Shape(
            InvalidPathShapeError::InvalidComponent("/a/..".to_owned()),
        )),
        RuleError::BadConfigPath(InvalidConfigFilePathError::OutsideRoots("/home".to_owned())),
        RuleError::BadConfigPath(InvalidConfigFilePathError::Withheld(
            "/etc/shadow".to_owned(),
        )),
    ]
}

/// Every variant of [`RuleError`], with each nested value's variants too.
fn samples() -> Vec<RuleError> {
    let mut all = plain_problems();
    all.extend(valued_problems());
    all.extend(
        checks_of_every_kind()
            .into_iter()
            .map(|check| RuleError::DuplicateCheck(Box::new(check))),
    );
    all.extend(wrapped_problems());

    all
}

/// The parser's problem with the catalog file `gaming.toml` holding `text`.
fn broken(text: &str) -> CatalogError {
    ToggleCatalog::parse(text, "gaming.toml").unwrap_err()
}

fn files_of_every_kind() -> Vec<CatalogError> {
    vec![
        CatalogError::Read {
            path: PathBuf::from("/usr/share/garuda-toolbox/catalog/gaming.toml"),
            error: Arc::new(io::Error::from(io::ErrorKind::NotFound)),
        },
        broken("= 3"),
        CatalogError::Invalid {
            source_name: "gaming.toml".to_owned(),
            id: "steam".to_owned(),
            problem: RuleError::EmptyTitle,
        },
    ]
}

fn shows_raw_id(text: &str) -> bool {
    RAW_ID_PREFIXES.iter().any(|prefix| text.contains(prefix))
}

/// Runs `check` with each language set on its own context, the English
/// one first.
fn in_each_language(check: impl Fn(&egui::Context, &str)) {
    for language in ["en-US", "de-DE"] {
        let ctx = egui::Context::default();
        set_language(&ctx, &language.parse().unwrap());
        check(&ctx, language);
    }
}

/// A sentence without its text would show the bare id, in each language.
#[test]
fn every_problem_has_its_text_in_each_language() {
    in_each_language(|ctx, language| {
        for problem in samples() {
            let text = problem_text(ctx, &problem);

            assert!(
                !text.is_empty() && !shows_raw_id(&text),
                "{language}: {text}"
            );
        }
    });
}

#[test]
fn every_file_problem_has_its_text_in_each_language() {
    in_each_language(|ctx, language| {
        for failed in files_of_every_kind() {
            let text = file(ctx, &failed);

            assert!(!shows_raw_id(&text), "{language}: {text}");
        }
    });
}

#[test]
fn an_invalid_entry_names_its_file_and_id() {
    let ctx = egui::Context::default();
    let failed = CatalogError::Invalid {
        source_name: "gaming.toml".to_owned(),
        id: "steam".to_owned(),
        problem: RuleError::EmptyTitle,
    };

    assert_eq!(
        file(&ctx, &failed),
        "gaming.toml: entry \"steam\": empty title"
    );
}

#[test]
fn an_unknown_requirement_reads_in_german() {
    let ctx = egui::Context::default();
    set_language(&ctx, &"de-DE".parse().unwrap());
    let problem = RuleError::UnknownRequirement("cups".to_owned());

    assert_eq!(
        problem_text(&ctx, &problem),
        "benötigt „cups“, aber diesen Eintrag gibt es im Katalog nicht"
    );
}

#[test]
fn a_cycle_reads_back_to_its_first_entry() {
    let ctx = egui::Context::default();
    let problem = RuleError::RequirementCycle(vec!["a".to_owned(), "b".to_owned()]);

    assert_eq!(
        problem_text(&ctx, &problem),
        "the requirements form a cycle: a -> b -> a"
    );
}

/// The parser quotes the broken line of the file, which is outside text.
#[test]
fn hidden_characters_of_a_broken_file_stay_out_of_the_problem_text() {
    let ctx = egui::Context::default();
    let failed = broken("steam\u{1b}[2J\u{202e} = ");
    assert!(failed.to_string().contains('\u{1b}'), "{failed}");

    let shown = file(&ctx, &failed);

    assert!(!shown.contains('\u{1b}'), "{shown:?}");
    assert!(!shown.contains('\u{202e}'), "{shown:?}");
    assert!(shown.contains("steam"));
}
