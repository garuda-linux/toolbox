use std::collections::VecDeque;

use toolbox_cli::Exit;
use toolbox_cli::output::{Paint, Style};

use super::{Shape, Watch, watch};
use crate::out::{Out, OutputSettings};
use crate::status::{Package, Part, StatusView};

/// A reader that left, as `| head` does.
struct Gone;

impl std::io::Write for Gone {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn view(updates: usize) -> StatusView {
    let packages = (0..updates)
        .map(|at| Package {
            name: toolbox_plan::PackageName::new(format!("package-{at}")).unwrap(),
            from: toolbox_text::plain("1"),
            to: toolbox_text::plain("2"),
        })
        .collect();

    StatusView {
        updates: Part::Ok { value: packages },
        aur_updates: Part::Unavailable,
        files_to_merge: Part::Ok { value: Vec::new() },
        last_update_days: Part::Ok { value: Some(0) },
        health: Part::Ok { value: Vec::new() },
        restart_needed: Part::Ok { value: false },
        facts: None,
        stale: false,
    }
}

fn text() -> Shape {
    Shape::Text {
        paint: Paint::new(Style::Plain),
        verbose: false,
    }
}

#[test]
fn the_facts_show_under_the_time_and_again_only_once_they_changed() {
    let mut watching = Watch::new(text());

    let first = watching.next(&view(0), "14:02").unwrap();
    assert!(first.starts_with("14:02\nStatus\n"), "{first}");

    assert_eq!(watching.next(&view(0), "14:03"), None);

    let changed = watching.next(&view(2), "14:04").unwrap();
    assert!(changed.starts_with("\n14:04\nStatus\n"), "{changed}");
    assert!(changed.contains("2 packages"), "{changed}");
}

#[test]
fn brief_is_one_line_behind_the_time() {
    let mut watching = Watch::new(Shape::Brief);

    assert_eq!(
        watching.next(&view(0), "14:02").as_deref(),
        Some("14:02  all good\n")
    );
    assert_eq!(
        watching.next(&view(1), "14:03").as_deref(),
        Some("14:03  1 update\n")
    );
}

/// A change the line does not show, such as another package to update,
/// prints nothing.
#[test]
fn brief_prints_again_only_once_its_line_changed() {
    let mut watching = Watch::new(Shape::Brief);
    let mut other = view(1);
    if let Part::Ok { value } = &mut other.updates
        && let Some(package) = value.first_mut()
    {
        package.name = toolbox_plan::PackageName::new("other").unwrap();
    }

    assert!(watching.next(&view(1), "14:02").is_some());
    assert_eq!(watching.next(&other, "14:03"), None);
}

/// JSON Lines: one object per change, the shape `status --json` has.
#[test]
fn json_is_one_line_per_change() {
    let mut watching = Watch::new(Shape::Json);

    let line = watching.next(&view(0), "14:02").unwrap();

    assert!(line.starts_with("{\"schema\":1,\"updates\":"), "{line}");
    assert!(
        line.ends_with("}\n") && line.matches('\n').count() == 1,
        "{line}"
    );
    assert_eq!(watching.next(&view(0), "14:03"), None);
}

/// Ctrl+C is the way to end a watch, so it ends with 0, as SIGTERM and
/// SIGHUP do.
#[test]
fn a_watch_reads_until_ctrl_c_and_ends_with_0() {
    let mut reads = VecDeque::from([view(0), view(0), view(3)]);
    let mut waits = VecDeque::from([false, false, true]);
    let mut out = Vec::new();

    let exit = watch(
        Watch::new(Shape::Brief),
        || reads.pop_front().unwrap(),
        || waits.pop_front().unwrap(),
        || "09:00".to_owned(),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Success);
    assert_eq!(reads, VecDeque::new());
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "09:00  all good\n09:00  3 updates\n"
    );
}

#[test]
fn a_watch_whose_output_is_gone_ends_after_its_first_write() {
    let mut reads = VecDeque::from([view(0), view(3)]);
    let mut writer = Gone;
    let mut out = Out::new(&mut writer, OutputSettings::default());

    let exit = watch(
        Watch::new(Shape::Brief),
        || reads.pop_front().unwrap(),
        || false,
        || "09:00".to_owned(),
        &mut out,
    );

    assert_eq!(exit, Exit::Success);
    assert_eq!(reads.len(), 1);
    assert_eq!(out.finish().failed, Some(std::io::ErrorKind::BrokenPipe));
}
