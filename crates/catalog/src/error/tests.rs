use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{CatalogError, LoadProblem};

fn unreadable() -> CatalogError {
    CatalogError::Read {
        path: PathBuf::from("/usr/share/garuda-toolbox/catalog/gaming.toml"),
        error: Arc::new(io::Error::from(io::ErrorKind::NotFound)),
    }
}

/// The parser's error for the broken `text`.
fn syntax_file(text: &str) -> CatalogError {
    CatalogError::Syntax {
        source_name: "a.toml".to_owned(),
        error: toml::from_str::<toml::Table>(text).unwrap_err(),
    }
}

#[test]
fn a_load_problem_keeps_the_file_with_its_words() {
    let problem = LoadProblem::from(&unreadable());

    assert!(matches!(
        problem.problems.as_slice(),
        [CatalogError::Read { path, error }]
            if path == Path::new("/usr/share/garuda-toolbox/catalog/gaming.toml")
                && error.kind() == io::ErrorKind::NotFound
    ));
}

#[test]
fn several_problems_become_one_with_every_file() {
    let first = LoadProblem {
        problems: vec![syntax_file("= 3")],
    };

    let second = LoadProblem {
        problems: vec![CatalogError::Read {
            path: PathBuf::from("b.toml"),
            error: Arc::new(io::Error::from(io::ErrorKind::NotFound)),
        }],
    };

    let joined = LoadProblem::joined(vec![first, second]).unwrap();

    assert!(matches!(
        joined.problems.as_slice(),
        [
            CatalogError::Syntax { source_name, error },
            CatalogError::Read { path, error: read },
        ] if source_name == "a.toml"
            && *error == toml::from_str::<toml::Table>("= 3").unwrap_err()
            && path == Path::new("b.toml")
            && read.kind() == io::ErrorKind::NotFound
    ));
    assert!(LoadProblem::joined(Vec::new()).is_none());
}
