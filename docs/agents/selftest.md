# Self-test

`scripts/selftest.sh [suite]` (default `all`) builds the app with the
`selftest` feature and runs it on headless weston with the software Vulkan
driver. It prints `SELFTEST PASS` or `FAIL` and writes `result` for
`scripts/selftest-junit.sh`. Shots land in the run's `shots/`, the app's
output in `out.log`. `SELFTEST_BINARY` runs a build of the `selftest`
feature instead of building one, as `scripts/lima-profile.sh` and
`scripts/garuda-selftest.sh` do.

- Suites live in `app/gui/src/selftest/`, one file per page. The enum
  `Suite` in `selftest/suite.rs` lists them.
- The runner (`selftest/runner.rs`) is an egui plugin. After each frame it
  reads the AccessKit tree, before the next it feeds the step's events.
  Steps find controls by accessible name. It waits for animations to
  settle before a shot.

## Rules

- The self-test never changes the machine. The helper runs with
  `GARUDA_TOOLBOX_HELPER=dry-run`, every other effect is a dry-run port (see [Dry run](architecture.md#dry-run)).
- Probes read the real system. Where Garuda tools may be missing, a step
  waits for either state (`Step::WaitEither`).
- The script gives the run its own environment:
  - `GARUDA_TOOLBOX_SELFTEST_CONFIGS` points Config Files at a copy of
    `tests/selftest/configs`, plus a link out of the config folders, a
    non-text file and a `.bashrc`. The reset tab of Maintenance takes
    its `root/etc/skel` and `home` from there too, never the user's home
  - its own `settings.toml` with `show_aur = true`, so `packages-aur`
    runs offline against `SampleAur`
  - `--boot-repair` for the `bootrepair` and `all` suites
- `Suite::needs` says what a suite needs. `all` holds the suites that need
  nothing, the scripts run each other one by name:
  - `Needs::Pacman` (`packages-arch`, `packages-aur-orders`): pacman's
    databases
  - `Needs::HeldQueue` (`queue-held`): starts while the suite holds the
    queue's lock, as `queue apply` in a terminal does, until
    `Step::ReleaseQueue`. It writes the queue file a killed `queue apply`
    leaves. It refuses a queue file that exists already, and one outside the
    `state` folder beside the shots
  - `Needs::Systemd` (`services-systemd`): systemd on a system bus, which
    the `arch-selftest` container lacks. Only `scripts/garuda-selftest.sh`
    runs it
  - `Needs::NetworkManager` (`services-session`): systemd with
    NetworkManager enabled, which the `garuda-distrobox` image lacks. The
    suite switches it off at boot, in the dry run, and answers the page's
    question and the one at Apply. No script or CI job runs it. Run
    `scripts/selftest.sh services-session` on a host that has it, after a
    change to either question
- `suite/tests.rs` holds the names in `.gitlab-ci.yml` and the scripts
  against the enum, and gives every `PageId` its suite.
- `scripts/coverage.sh` runs the suites of `COVERAGE_SELFTESTS` (default
  `all`) instrumented.
- Real root actions are tested by `scripts/arch-it.sh` (see
  [toolchain.md](toolchain.md#arch-integration-tests)).

## On Garuda

`scripts/garuda-selftest.sh [--keep] [--no-build] [suite...]` runs the
suites in the newest `garuda-distrobox` image with systemd as init, so the
shots show real reads instead of "could not be read" banners. The Arch
container builds the binary (`scripts/arch-build.sh`), the Garuda container
installs weston and lavapipe and runs `scripts/selftest.sh` as a user of its
own. Shots land in `target/garuda-selftest/runs/`. It needs podman or
docker and pulls the image on every run.
