use super::count_at;

const RULE: &str = "exists-hides-failure";
const PROBE: &str = "crates/system/src/boot.rs";

#[test]
fn exists_on_a_path_is_reported() {
    for text in [
        "fn f() { root.join(file).exists(); }\n",
        "fn f() { !path\n.exists(); }\n",
        "fn f() { files.iter().any(|file| Path::exists(file)); }\n",
        "fn f() { files.iter().all(std::path::Path::exists); }\n",
    ] {
        assert_eq!(count_at(RULE, PROBE, text), 1, "{text}");
    }
}

#[test]
fn try_exists_and_other_exists_pass() {
    for text in [
        "fn f() { path.try_exists()?; }\n",
        "fn f() { catalog.exists(name); }\n",
        "fn f() { Entry::exists(name); }\n",
        "fn f() { path.is_file(); }\n",
        "fn f() {\n// toolbox-lint: allow(exists-hides-failure) `/` is open to everybody.\npath.exists();\n}\n",
    ] {
        assert_eq!(count_at(RULE, PROBE, text), 0, "{text}");
    }
}

#[test]
fn other_crates_and_test_code_pass() {
    let text = "fn f() { path.exists(); }\n";

    for path in [
        "crates/exec/src/repair/disks.rs",
        "crates/system/src/boot/tests.rs",
        "crates/system/src/test_support.rs",
        "crates/system/tests/arch.rs",
    ] {
        assert_eq!(count_at(RULE, path, text), 0, "{path}");
    }
}
