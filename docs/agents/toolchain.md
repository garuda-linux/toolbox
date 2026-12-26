# Toolchain, lints and CI

## Checks

- Nix (`nix/checks.nix`) runs the checks of
  [AGENTS.md](../../AGENTS.md#checks-all-must-pass), not the self-test or
  the container and VM tests. Nothing built by Nix ships.
  Arch (`ci/arch/`) runs the release build on stable Rust, the MSRV check,
  the self-test, the helper integration tests and the PKGBUILD.
- prek hooks (`nix/git-hooks.nix`) run clippy, cargo-shear, `manifests-check`, file sizes, `toolbox-lint`,
  treefmt, trufflehog and convco on every commit.
- The `jscpd` hook (`scripts/jscpd.sh`) fails on exact clones that the
  changed files add over HEAD. HEAD's clones live in the git-ignored
  `.jscpd-baseline.json`. Without `jscpd` on PATH it skips, so CI does not
  run it. `.jscpd.json` holds the scan settings for the hook, the MCP
  server and the editor: Rust, shell, Nix and en-US Fluent, without tests,
  fixtures and derive lists.
- The `tests` check adds `cargo test --doc`, since nextest runs no doc
  tests. Advisories need the network, so the GitLab job `advisories` runs
  them on every default-branch and tag pipeline and a pipeline schedule.
  A release needs it to pass. `unmaintained = "all"` in `deny.toml`, so
  an exception is an `ignore` entry with the date and the reason.
- The PKGBUILD builds with `cargo auditable`, so the binaries carry their
  dependency list for `cargo audit bin`.
- The shared CI include is pinned to a commit and the `alpine` and
  `archlinux` images to a digest.
- Renovate merges minor and patch updates by itself, not majors, not the
  crates the root helper links (a test of `toolbox-xtask` checks that
  `renovate.json` lists them), not the Nix lock and not the lock file
  maintenance, which moves transitive crates past the wait. A crate
  release waits 7 days before Renovate offers it.
- A new GitLab check job goes into `.release-needs`, unless its rules
  leave it out of tag pipelines.

## Cargo and lints

- cargo-shear finds unused dependencies. A dependency taken only for a
  feature goes into `[workspace.metadata.cargo-shear]` `ignored`.
- `cargo xtask manifests-check` reads every `Cargo.toml`. A member takes
  each dependency with `workspace = true`, and an external crate in
  `[workspace.dependencies]` has `default-features = false`. A crate that
  keeps them has the comment ``# `default-features`: <reason>`` right above
  its entry. `once_cell`, `lazy_static` and `async-trait` are refused
  without exception, the language has its own by now. It also holds each
  crate to the [link rules](architecture.md#crates), dev-dependencies
  aside.
- A crate a dependency also links takes a requirement of the same minor
  (`0.49.0` for epaint's skrifa), so Cargo keeps one copy in the binary.
  Its comment names the dependency, and `bans.deny` in `deny.toml`
  refuses a second copy of it. `openssl` and `native-tls` are banned
  there, since HTTPS is rustls alone. An `=` pin only where the exact
  release matters, such as the Tracy protocol.
- All versions in `[workspace.dependencies]`, metadata in
  `[workspace.package]`.
- One pinned nightly (`nix/rust-toolchain.nix`), only rustfmt uses its
  options. The code also builds on Arch's stable `rust` and on
  `rust-version`.
- clippy's pedantic, nursery and cargo groups are denied, plus picked
  `restriction` lints. Exceptions use `#[expect(lint, reason = …)]`, never
  `#[allow]`. `unsafe` also needs a `// SAFETY:` line above the block.
- `#[must_use]` only where dropping the value is a bug. Typed errors
  as [architecture.md](architecture.md#errors) says.
- A function takes one `bool` parameter at most (`max-fn-params-bools` in
  `clippy.toml`), tests too. Two become enums or a struct.
- A function takes seven arguments at most (`too-many-arguments-threshold`).
  Never a tuple as a parameter to stay under it: a struct where two values
  share a type or a group recurs, plain arguments otherwise.
- `let_underscore_drop` stays off: every ignored egui `Response` and
  `PathBuf` counts as a value with a destructor. rustc refuses `let _ =`
  on a lock guard by default.
- Release profile: fat LTO, `overflow-checks` on, so a wrapped size stops
  the root helper. No `panic = "abort"`: a panic in a service ends that
  task alone.
- `scripts/release.sh` cuts a release, as in the other Garuda repositories.
  `cz bump --files-only` writes the version to `Cargo.toml`,
  `packaging/PKGBUILD` and `nix/package.nix` (`.cz.yaml`), the version and
  date go to the top of `<releases>` in the metainfo, git-cliff prepends
  the release to `CHANGELOG.md` (`cliff.toml`), then one
  `chore(release): <version>` commit and the tag. Prepending keeps earlier
  entries, the Electron app's releases up to 6.3.0 too. A hand-written
  `## Unreleased` section becomes the release's entry instead, as for the
  Rust rewrite (7.0.0).

### Rules of toolbox-lint for code

These hold for shipped code, not for `tests`, `benches`, `testing` and
`test_support` modules or an item under a `cfg` of tests alone. The rest of
the rules, in `app/lint/src/rules/`, are on comments, spacing and programs.
Each rule's module says what it cannot see, since the linter reads syntax
without types.

| Rule                   | Refuses                                                                                                  |
| ---------------------- | -------------------------------------------------------------------------------------------------------- |
| `string-error`         | a `Result<_, String>` type                                                                               |
| `blocking-in-async`    | a `std::fs` call, `thread::sleep` or a std `Command` run directly in an `async fn` or block              |
| `glob-reexport`        | `pub use path::*`                                                                                        |
| `getter-prefix`        | a method `get_<name>`, unless a trait or a D-Bus interface names it                                      |
| `bounds-on-type`       | `Clone`, `Debug` and the like as a bound on a `struct` or `enum`                                         |
| `unbounded-channel`    | tokio's `unbounded_channel`, crossbeam's `unbounded` and std's `mpsc::channel` without a reason          |
| `catch-unwind`         | `std::panic::catch_unwind` without a reason                                                              |
| `deref-inheritance`    | an `impl Deref` without a reason                                                                         |
| `io-in-pure-crate`     | `std::fs`, `process`, `env`, `net`, `thread` and the clocks of std in `plan`, `text`, `state` and `core` |
| `exists-hides-failure` | `Path::exists` in `system`, which hides a failed lookup. `try_exists` tells it                           |
| `lost-read-error`      | a read that fails in a crate that reads the system, with nothing logged and no error passed on           |
| `error-as-text`        | a `map_err` whose whole result is text                                                                   |
| `discarded-result`     | a statement that ends in `.ok()`, except on a channel, a `OnceLock` or the terminal                      |
| `dialog-answers`       | a kit `Modal` in the app whose answers stand right below a body that does not scroll                     |
| `raw-focus`            | `request_focus` in the app, where `focus_as_keyboard` and `pass_focus` show the mark after a key         |

The reason goes into `// toolbox-lint: allow(<rule>) <reason>` on the line
above.

`scripts/lint.sh --fix` writes the missing blank lines of
`separate-statements` and `blank-before-comment` and reports what is left.
`separate-statements` asks for no line in a block of up to three statements
or between two guards in a row, and never asks to remove one.
A file that does not parse is not fixed. An allow behind a statement no
longer covers the comment below it once a blank line stands between them.

## Packaging

- `scripts/install.sh` is the only place that knows where files go, for
  both `nix/package.nix` and `packaging/PKGBUILD`.
- The desktop file is named like the binary and the Wayland app_id
  (`APP_ID` in `app/gui/src/main.rs`), so the compositor finds its icon.
  Validate it and the metainfo with `desktop-file-validate` and
  `appstreamcli validate --no-net`.
- In the PKGBUILD only `prepare()` touches the network, `build()` and
  `check()` run `--frozen`. `check()` uses nextest: a plain `cargo test`
  runs a crate's tests as threads of one process, where tests that share
  process-wide state (signal handlers, caches, a folder) fail now and
  then. Tests still stay independent, so both runners pass.
- Every program the app or the helper starts is in `depends` or
  `optdepends`, with a comment naming the reason. The exception is the
  editor `ne`, which no repository packages. The release PKGBUILD in
  `garuda-linux/pkgbuilds` copies these lists, `package()` and `options`.

## Arch integration tests

`scripts/arch-it.sh [cargo test arguments]` runs tests as root in
`ci/arch/Containerfile`, with an offline repository of test packages (`ci/arch/make-repo.sh`). The container has no
systemd, polkit or pkexec.

- The probes in `crates/system/tests/arch*.rs` and the helper's tests in
  `app/helper/tests/arch.rs` and `app/helper/tests/arch/` are
  `#[ignore = "needs the Arch container"]`, so elsewhere they count as
  skipped. `arch-it.sh` and the `arch-helper-it` job run them with
  `--include-ignored --test-threads=1`.
- `ada` (made by `ci/arch/setup.sh`) is the user of the AUR cases in
  `app/helper/tests/arch/aur*.rs`, which build with real makepkg.
- Every new root action adds a test in `app/helper/tests/arch.rs` or
  `app/helper/tests/arch/`. Account tests use `toolbox-test-user-*` and
  `toolbox-test-grp-*`.

## Lima integration tests

`scripts/lima-it.sh [--keep] [--no-build] [--suite LIST]` covers what the
container cannot run: systemd units, locales, DKMS and NetworkManager. It
builds the package with `scripts/arch-package.sh --nocheck`, or with
`--no-build` takes the package of the `Cargo.toml` version from
`target/arch-package/`. It starts a Garuda Lima VM (`tests/lima/garuda.yaml`), installs the package with dkms,
v4l2loopback-dkms and networkmanager, and drives the CLI with `--yes`. At
the end it restarts the VM once and checks that the changes survive the
boot.

- `GARUDA_LIMA_IMAGE` is the qcow2, a path or a URL (default
  `target/lima/garuda-lima.qcow2`). `GARUDA_LIMA_IMAGE_DIGEST` takes
  `sha256:<hex>` for a URL. Lima downloads and caches it.
- Without `GARUDA_LIMA_IMAGE`, `scripts/lima-image.sh` downloads the
  official image whenever image-builder (GitLab project 88656556) has a
  newer one, the package `garuda-lima` version `latest`, and checks it
  against the SHA-256 of the newest upload the package lists. A run
  on another day may test a newer image.
- The image boots with systemd-boot and UKIs, ESP at `/efi`. The GRUB
  settings, Boot Repair and Plymouth have no checks here.
- The CLI runs on a terminal through `script(1)`, each call limited to
  10 minutes. A polkit rule lets the Lima user run the helper without a
  password: over SSH no agent runs, and pkexec would ask on the terminal
  for a password the user does not have.
- Needs KVM, the network and `limactl` and `jq` on the host. No CI runner
  has them, so it runs by hand before every release, and
  `scripts/release.sh` asks for it.
- Logs per check land in a new `$TMPDIR/garuda-toolbox-it.XXXXXX/` per
  run, or in `$LIMA_IT_ROOT/garuda-toolbox-it/` when that is set.

### Suites

`--suite basic,upgrade,faults,accounts,sdboot,aur` picks the suites, `basic` (the
checks above) by default. One file per suite in `scripts/lima-it/`
defines `suite_<name>`. After the setup a `limactl snapshot` (tag `base`)
is taken, and every suite after the first, and every part of a suite that
breaks the system, starts from it again.

| Suite      | What it checks                                                                                                                                                                                                                                                    |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `upgrade`  | `update`, a package in and out, maintenance tasks, `linux-lts` installed and removed, on the real mirrors                                                                                                                                                         |
| `faults`   | Cuts the power while pacman runs, then blocks the network for an install                                                                                                                                                                                          |
| `accounts` | Adds, changes, locks and removes an account, each proven by `su` on a terminal                                                                                                                                                                                    |
| `sdboot`   | `loader.conf` settings, `kernels default` and a new kernel parameter, then a restart into the rebuilt UKI                                                                                                                                                         |
| `aur`      | `packages install --aur` on a terminal: the review (Enter declines, `y` installs), a second install, a build with a make dependency, an upgrade, a symlinked `~/.cache`, a conflict, and that sudo keeps the helper's stdin socket. Needs the network and the AUR |

- A snapshot of the running VM takes a second, after a `sync` so the
  setup is on the disk. `restore_base` stops the VM, applies the snapshot
  and boots it, because memory loaded into a QEMU started after the
  snapshot lost SSH or name lookups. It waits until `archlinux.org`
  resolves.
- Lima's SSH master socket dies with a restore or a forced stop, and every
  connection through it hangs until it times out, so `wait_ssh` deletes it
  first.
- A stopped QEMU holds its disk a moment longer, so `wait_qemu_gone` waits
  for it before the next start.
- Never take or apply a snapshot while a check runs in the VM: the
  restore rolls the check's system back under it.
- A secret goes in on standard input through `tp`, without `script(1)`,
  which would echo it into the log.

## Dev loop

`scripts/dev.sh` (`start-dev` in the dev shell) restarts the app on
changes. Debug builds read catalogs from the checkout. On NixOS the
package, pacman and Garuda probes report "not available": test real
behaviour on Arch.

In a debug build F12 shows egui's debug aids: the rect and size of the widget under the pointer, where the next widget goes, and the pointer's hits (`app/gui/src/debug_overlay.rs`).

`KITTEST_RECORD=1 cargo nextest run ...` records every kittest harness
of the run to `tests/snapshots/recordings/<test>_<n>.mp4` of its crate
(git-ignored), `KITTEST_RECORD=open` to a temporary file it then opens.
It needs `ffmpeg` with libx264, which the dev shell has.

### Live inspection

`scripts/inspect.sh [app arguments]` builds the app with the dev-only
feature `inspection` and starts it with `EGUI_INSPECTION=1`. The window
then serves the `egui_inspection` protocol on `127.0.0.1:5719`, without
authentication: its AccessKit tree, input events, screenshots and
resizes.

The `egui-mcp` server of the `egui_mcp` crate connects to that address
with its `attach` tool. Installing it and registering it with an agent
is left to the user. Screenshots need a visible window. The feature
stays out of the default features, the package and CI.
