use crate::{MenuEntryId, PackageName};

#[test]
fn an_entry_goes_with_the_kernel_in_its_id_alone() {
    let goes = |id: &str, kernel: &str| {
        MenuEntryId::new(id)
            .unwrap()
            .goes_with(&PackageName::new(kernel).unwrap())
    };

    let lts = "gnulinux-advanced-ab-12>gnulinux-linux-lts-fallback-ab-12";
    assert!(goes(lts, "linux-lts"));
    assert!(!goes(lts, "linux"));
    assert!(goes("gnulinux-linux-advanced-ab-12", "linux"));
    assert!(!goes("gnulinux-simple-ab-12", "linux"));
    assert!(!goes("osprober-gnulinux-linux-advanced-ab-12", "linux"));
}
