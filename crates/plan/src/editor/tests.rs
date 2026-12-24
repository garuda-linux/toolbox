use strum::VariantArray as _;

use super::{EditCopy, Editor, InvalidEditCopyError};
use crate::action::testing::shown_user;
use crate::{InvalidPathShapeError, UserAction};

const COPY: &str = "/run/user/1000/garuda-toolbox/edit/7-a/fstab";

fn copy(text: &str) -> EditCopy {
    EditCopy::new(text).unwrap()
}

#[test]
fn a_variable_picks_an_editor_by_its_program_name() {
    let picks = [
        ("micro", Editor::Micro),
        ("nano", Editor::Nano),
        ("vim", Editor::Vim),
        ("nvim", Editor::Neovim),
        ("vi", Editor::Vi),
        ("helix", Editor::Helix),
        ("hx", Editor::Helix),
        ("emacs", Editor::Emacs),
        ("ne", Editor::Ne),
        ("joe", Editor::Joe),
        ("mcedit", Editor::Mcedit),
        ("/usr/local/bin/vim", Editor::Vim),
        ("  nvim  ", Editor::Neovim),
        ("emacs -nw", Editor::Emacs),
        ("/opt/x/nano --rcfile /tmp/evil", Editor::Nano),
    ];

    for (value, editor) in picks {
        assert_eq!(Editor::from_variable(value), Some(editor), "{value}");
    }
}

#[test]
fn anything_else_in_a_variable_picks_nothing() {
    for value in [
        "",
        "   ",
        "code --wait",
        "kate",
        "gedit",
        "sh -c 'rm -rf ~'",
        "vim;rm",
        "nano&&id",
        "Vim",
        "sudoedit",
        "/usr/bin/",
        "env vim",
    ] {
        assert_eq!(Editor::from_variable(value), None, "{value}");
    }
}

#[test]
fn every_editor_has_a_name_and_a_fixed_path() {
    for &editor in Editor::VARIANTS {
        let path = editor.program().path();

        assert!(path.starts_with("/usr/bin/"), "{path}");
        assert_eq!(
            Editor::from_variable(editor.names().first().copied().unwrap()),
            Some(editor)
        );
    }

    assert_eq!(Editor::Neovim.program().path(), "/usr/bin/nvim");
}

#[test]
fn the_editor_opens_the_copy_and_emacs_stays_in_the_terminal() {
    let edit = |editor| {
        shown_user(&UserAction::EditFile {
            editor,
            copy: copy(COPY),
        })
    };

    assert_eq!(
        edit(Editor::Micro),
        [format!("micro -colorscheme simple -backup false {COPY}")]
    );
    assert_eq!(
        edit(Editor::Neovim),
        [format!(
            "nvim -c 'highlight Normal ctermbg=NONE guibg=NONE | highlight NonText ctermbg=NONE guibg=NONE' {COPY}"
        )]
    );
    assert_eq!(
        edit(Editor::Mcedit),
        [format!("mcedit -S modarcon16-defbg {COPY}")]
    );
    assert_eq!(edit(Editor::Emacs), [format!("emacs -nw {COPY}")]);
}

#[test]
fn a_copy_is_a_file_in_the_folder_of_its_edit() {
    for text in [
        COPY,
        "/home/user/.cache/garuda-toolbox/edit/7-a/grub",
        "/run/user/1000/garuda-toolbox/edit/7-a/20-gpu.conf",
        "/run/user/1000/garuda-toolbox/edit/7-a/a file",
    ] {
        assert_eq!(copy(text).as_str(), text);
    }

    for text in [
        "/etc/fstab",
        "/run/user/1000/garuda-toolbox/fstab",
        "/run/user/1000/garuda-toolbox/edit",
        "/run/user/1000/garuda-toolbox/edit/fstab",
        "/run/user/1000/garuda-toolbox/edit/7-a/sub/fstab",
        "/run/user/1000/xgaruda-toolbox/edit/7-a/fstab",
        "/garuda-toolbox/edit",
    ] {
        assert_eq!(
            EditCopy::new(text).unwrap_err(),
            InvalidEditCopyError::OutsideEditFolder(text.to_owned()),
            "{text}"
        );
    }
}

#[test]
fn a_copy_names_its_hidden_character() {
    let hidden = ['\u{200b}', '\u{202e}'];

    for character in hidden {
        let text = format!("/run/user/1000/garuda-toolbox/edit/7-a/a{character}b");

        assert_eq!(
            EditCopy::new(text).unwrap_err(),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidCharacter(character)),
            "{character:?}"
        );
    }
}

#[test]
fn a_copy_cannot_climb_or_be_relative() {
    assert_eq!(
        EditCopy::new("run/garuda-toolbox/edit/7-a/x").unwrap_err(),
        InvalidEditCopyError::Relative("run/garuda-toolbox/edit/7-a/x".to_owned())
    );
    assert_eq!(
        EditCopy::new("-rf").unwrap_err(),
        InvalidEditCopyError::Relative("-rf".to_owned())
    );

    for text in [
        "/run/garuda-toolbox/edit/7-a/../../../etc/fstab",
        "/run/garuda-toolbox/edit/7-a/..",
        "/run/garuda-toolbox/edit/7-a/",
        "/run//garuda-toolbox/edit/7-a/x",
        "/run/./garuda-toolbox/edit/7-a/x",
    ] {
        assert_eq!(
            EditCopy::new(text).unwrap_err(),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidComponent(text.to_owned())),
            "{text}"
        );
    }

    assert_eq!(
        EditCopy::new("/run/garuda-toolbox/edit/7-a/a\nb").unwrap_err(),
        InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidCharacter('\n'))
    );
    assert_eq!(
        EditCopy::new(format!(
            "/{}/garuda-toolbox/edit/7-a/x",
            "a".repeat(super::MAX_PATH_BYTES)
        ))
        .unwrap_err(),
        InvalidEditCopyError::Shape(InvalidPathShapeError::TooLong {
            max: super::MAX_PATH_BYTES
        })
    );
}

#[test]
fn an_edit_action_is_checked_again_when_it_is_decoded() {
    let action = UserAction::EditFile {
        editor: Editor::Helix,
        copy: copy(COPY),
    };

    let json = serde_json::to_string(&action).unwrap();

    assert_eq!(
        json,
        format!("{{\"kind\":\"edit-file\",\"editor\":\"helix\",\"copy\":\"{COPY}\"}}")
    );
    assert_eq!(serde_json::from_str::<UserAction>(&json).unwrap(), action);
    serde_json::from_str::<UserAction>(&json.replace("helix", "bash")).unwrap_err();
    serde_json::from_str::<UserAction>(&json.replace(COPY, "/etc/fstab")).unwrap_err();
}

#[test]
fn a_copy_parses_from_str_and_borrows_as_str() {
    let parsed: EditCopy = COPY.parse().unwrap();

    assert_eq!(parsed.as_ref(), COPY);
    assert_eq!(parsed.to_string(), COPY);
    assert_eq!(format!("{parsed:?}"), format!("{COPY:?}"));
    format!("{COPY}\0").parse::<EditCopy>().unwrap_err();
}

#[test]
fn a_copy_refuses_its_path_with_the_reason() {
    let folder = "/run/user/1000/garuda-toolbox/edit";
    let climbing = format!("{folder}/../fstab");
    let folder_only = format!("{folder}/");
    let long = format!("/{}", "a".repeat(4096));

    for (path, error) in [
        (
            String::new(),
            InvalidEditCopyError::Shape(InvalidPathShapeError::Empty),
        ),
        (
            "fstab".to_owned(),
            InvalidEditCopyError::Relative("fstab".to_owned()),
        ),
        (
            format!("{folder}/fs\0"),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidCharacter('\0')),
        ),
        (
            format!("{folder}/fs\n"),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidCharacter('\n')),
        ),
        (
            climbing.clone(),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidComponent(climbing)),
        ),
        (
            folder_only.clone(),
            InvalidEditCopyError::Shape(InvalidPathShapeError::InvalidComponent(folder_only)),
        ),
        (
            "/etc/fstab".to_owned(),
            InvalidEditCopyError::OutsideEditFolder("/etc/fstab".to_owned()),
        ),
        (
            format!("{folder}/fstab"),
            InvalidEditCopyError::OutsideEditFolder(format!("{folder}/fstab")),
        ),
        (
            long,
            InvalidEditCopyError::Shape(InvalidPathShapeError::TooLong { max: 4096 }),
        ),
    ] {
        assert_eq!(EditCopy::new(&path).unwrap_err(), error, "{path:?}");
    }
}
