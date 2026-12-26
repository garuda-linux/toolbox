//! Values of several kinds that hold each other, and random mixtures.

use regex::Regex;

use crate::diagnostics::redact::redact;
use crate::diagnostics::{Known, KnownUser};

const DROPPED: [&str; 5] = ["\u{200b}", "\u{200d}", "\u{1b}", "\u{fe0f}", "\u{34f}"];
const BETWEEN: [&str; 8] = [
    " ",
    " next ",
    "/",
    "=",
    "@",
    ", ",
    "\n",
    " \u{2764}\u{fe0f}",
];

/// The user's and the host's name stand in the others.
const VALUES: [&str; 12] = [
    "beef",
    "beef-pc7",
    "BEEF-PC7",
    r"beef\x2dpc7",
    "/home/beef",
    "PF3XYZ12",
    "0f1e2d3c-beef-6978-8796-a5b4c3d2e1f0",
    "0f1e2d3cbeef69788796a5b4c3d2e1f0",
    "52:55:be:ef:44:5b",
    "52_55_BE_EF_44_5B",
    ADDRESSES[0],
    ADDRESSES[1],
];

const ADDRESSES: [&str; 2] = ["8.8.4.4", "2606:4700:beef::1111"];

/// Numbers in a fixed order (Knuth's generator), so a failure comes back.
struct Dice(u64);

impl Dice {
    fn roll<T>(&mut self, sides: &[T]) -> T
    where
        T: Copy,
    {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        let side = usize::try_from(self.0 >> 33_u8).unwrap() % sides.len();
        sides[side]
    }
}

fn known(user: &str, host: &str) -> Known {
    Known {
        user: KnownUser::Named(user.to_owned()),
        host: Some(host.to_owned()),
        home: Some(format!("/home/{user}")),
        serials: vec!["PF3XYZ12".to_owned()],
    }
}

/// Each case is the user, the host, the text and what is uploaded.
#[track_caller]
fn check(cases: &[(&str, &str, &str, &str)]) {
    let wrong: Vec<_> = cases
        .iter()
        .map(|(user, host, text, wanted)| {
            let redacted = redact(text, &known(user, host));
            (redacted.text().to_owned(), wanted)
        })
        .filter(|(found, wanted)| found != *wanted)
        .collect();

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn one_value_inside_another_leaves_no_rest_of_it() {
    check(&[
        (
            "ada",
            "ada-latitude7490",
            "ada@ada-latitude7490",
            "<user>@<host>",
        ),
        ("ada", "ada-pc", r"mnt-ada\x2dpc.mount", "mnt-<host>.mount"),
        ("beef", "pc", "to 2606:4700:beef::1111", "to <ip-1>"),
        (
            "beef",
            "pc",
            "0f1e2d3c-beef-6978-8796-a5b4c3d2e1f0",
            "<uuid-1>",
        ),
        ("ada", "be", "at 52:55:be:1e:44:5b", "at <mac-1>"),
        ("ada", "user", "/home/ada by ada", "<home> by <user>"),
        ("ada", "home", "/home/ada", "<home>"),
        ("ada", "ada", "ada", "<user>"),
    ]);
}

#[test]
fn a_name_goes_with_its_own_ends_only() {
    check(&[
        (
            "ada",
            "pc",
            "/home/adamson /home/ada/x",
            "/home/adamson <home>/x",
        ),
        ("ada", "pc", "/home/ada_old", "<home>_old"),
        (
            "ada-",
            "pc",
            "by ada- and /home/ada-/x",
            "by <user> and <home>/x",
        ),
        (
            "ada-smith",
            "pc",
            r"home-ada\x2dsmith.mount",
            "home-<user>.mount",
        ),
        (
            "ada-smith",
            "pc",
            r"home-Ada\x2dsmith.mount",
            r"home-Ada\x2dsmith.mount",
        ),
    ]);
}

/// The serial starts once in the end of the folder and once behind it.
#[test]
fn a_serial_that_overlaps_itself_leaves_no_rest() {
    let known = Known {
        serials: vec!["f1e2d3cf".to_owned()],
        ..known("f1e2d3c", "pc")
    };

    let redacted = redact("in /home/f1e2d3c\u{200b}f1e2\u{200b}d3cf.", &known);

    assert_eq!(redacted.text(), "in <home>.");
}

/// A text of six values, and what stands around them.
fn mixture(dice: &mut Dice) -> (String, String) {
    let (mut text, mut around) = (String::from("= "), String::from("= "));
    let mut glued = false;

    for _ in 0_u8..6 {
        let value = dice.roll(&VALUES);

        // An address with a gap inside needs a sign at both ends.
        let is_address = ADDRESSES.contains(&value);
        let split = !(glued && is_address) && dice.roll(&[true, false]);

        for (at, letter) in value.char_indices() {
            if split && at > 0 && dice.roll(&[true, false, false]) {
                text.push_str(dice.roll(&DROPPED));
            }

            text.push(letter);
        }

        glued = !(split && is_address) && dice.roll(&[true, false]);
        if glued {
            text.push_str(dice.roll(&DROPPED));
        } else {
            let between = dice.roll(&BETWEEN);
            text.push_str(between);
            around.push_str(between);
        }
    }

    (text, around)
}

/// Digits of two values that only a gap parts can read as a third, so the
/// stand-ins are not compared.
#[test]
fn no_mixture_of_values_and_dropped_characters_keeps_a_part_of_one() {
    let stand_in = Regex::new("<[a-z]+(-[0-9]+)?>").unwrap();
    let mut dice = Dice(20_261_226);

    for _ in 0_u16..3000 {
        let (text, around) = mixture(&mut dice);

        let redacted = redact(&text, &known("beef", "beef-pc7"));

        assert_eq!(
            stand_in.replace_all(redacted.text(), ""),
            around,
            "{text:?}"
        );
    }
}
