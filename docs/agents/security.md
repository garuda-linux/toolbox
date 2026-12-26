# Security

The root and argv rules of [AGENTS.md](../../AGENTS.md#rules-for-every-change)
apply everywhere.

## Who runs what

| Runs as             | What                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| User                | the app, probes, user units and journals, user configuration files, `paru` (asks for root itself with `--sudo pkexec`), `paru -Po` and `makepkg` of an AUR build, `paru -G` and `git` of an AUR review (the review's `git` is hardened, see [The review](#the-review)), the editor, `rfkill`, `ping`, `traceroute`, `lsblk`, `bootctl list --json=short` where the ESP is readable, `pkttyagent` of the command line ([Polkit](#polkit)) |
| Root, through D-Bus | login1 `Reboot`, systemd1. Both check polkit themselves                                                                                                                                                                                                                                                                                                                                                                                  |
| Root, helper        | everything else, as typed `RootAction`s, one `pkexec` per apply, `pacman -U` of what the user built ([AUR installs](#aur-installs))                                                                                                                                                                                                                                                                                                      |

The app refuses to start as root.

## The helper

- `/usr/lib/garuda-toolbox/garuda-toolbox-helper`, off `PATH`, pinned by
  the polkit actions.
- It refuses to run when it is not root, when stdin is a terminal, or when
  the protocol version differs (read before the rest is decoded).
- `crates/plan/src/protocol/messages.txt` holds a sample of every request,
  root action, event and answer under its `PROTOCOL_VERSION`. A test fails
  when a message changes and the version does not. After a wanted change
  raise the version and run
  `UPDATE_SNAPSHOTS=1 cargo nextest run -p toolbox-plan protocol`. Not
  seen: a new optional field no sample sets, a nested value no sample uses,
  the secret lines, and the answers of `read`, `logs` and `fetch`, which
  carry no version.
- It starts in `/` and marks every inherited descriptor from 3 up
  close-on-exec (`app/helper/src/fds.rs`), so no program it starts gets a
  file or socket the caller left open.
- `apply` reads one `Request` from stdin and validates every step before
  the first runs. One invalid step rejects the request. A refused name is
  quoted with at most 64 characters, control characters spelled out.
- One `apply` is one session: a flat list of steps, one password, one
  process. A request may name gates (`Request::gates`), steps before which
  the helper waits. Gates are validated with the steps, before the first
  one runs: a gate on a step the request lacks, on the first step, or
  named twice rejects the request (`RequestError::UnknownGate`,
  `GateOnFirstStep`, `DuplicateGate`). A request without gates is
  unchanged.
- At a gate the helper sends `Event::Waiting { step }` and runs the step only
  after `Answer::Proceed { step }` with the same step id. While it waits it
  reads nothing else but `Cancel`, `Finish` (both end the run), `Resize`
  (kept for the next program), and the input lines, which are wiped and dropped. A
  closed stdin, SIGTERM and SIGHUP also end the run. A `Proceed` for another
  step, or one that comes when no gate waits, is ignored with a warning, and
  the wait goes on. Nothing is kept for a later gate, so a `Proceed` cannot
  pass a gate it was not sent for. A dry run waits at its gates too, so the
  app's flow is the same in both modes.
- A run that ends at a gate reports that step `Cancelled` without
  `Started`, as every step a finish or cancel kept from starting, reports
  no step after it and sends `Done`, as a cancel does. The `Invocation::Always`
  parts of the steps before the gate already ran, inside their own step.
- One helper runs a plan at a time. `run.lock` belongs to the app and ends
  with it, while the helper of a killed app still finishes its step. So
  `apply` holds an exclusive `flock` on `/run/garuda-toolbox-helper.lock`
  (`app/helper/src/alone.rs`) from before the preflight until the process
  ends. The file is made by root with mode 0600 and opened with
  `O_NOFOLLOW`, in a folder only root writes to: whoever can open a file can
  lock it, and a lock held by any user would keep every run out. A helper
  that has to wait sends `Event::OthersRun` once and heeds the same signals
  and answers as at a gate, a stopped wait ends like a stopped gate. A dry
  run, `read`, `logs` and `fetch` take no lock. When the file cannot be made
  or locked the plan runs without it and the log names the reason: a broken
  `/run` must not keep the system from being repaired.
- The AUR store `flock` is taken inside one stage
  (`crates/exec/src/aur.rs`), so a gate never sits on it.
- Programs run as argv at their fixed path (`Program::path`) with a clean
  environment: `PATH` is `/usr/local/sbin:/usr/local/bin:/usr/bin`
  (`SYSTEM_PATH`, `crates/exec/src/environment.rs`), the locale fixed.
  The variables of a `Command` are constants. One value from outside
  is the caller's uid in the variable `Command::caller_uid_in` names, filled
  from the `SO_PEERCRED` caller below, never from the request, and unset
  without a caller (`pty_runner/program.rs`). Only
  `garuda-update remote reset-audio` takes it, as `PKEXEC_UID`, because its
  script resets the audio of that user. The other is `LANG` for a
  `Command::system_lang` command, only grub-mkconfig of
  `GenerateGrubConfig`: the helper reads the root-owned `/etc/locale.conf`
  itself and passes its `LANG` only as a valid `LocaleName`, else the fixed
  locale stays. grub-mkconfig writes it into `grub.cfg` as `set lang=`,
  so the name's rule (letters, digits, `_.@-`) is what keeps it from
  adding commands there.
- `Runner::feed` is for secrets only ([Secrets](#secrets)).
  `Runner::check` pipes plain text to visudo and is used for nothing
  else (`crates/exec/src/check.rs`). Its output is not scrubbed. Its
  stdin has a writer thread of its own (`Policy::written_apart`), so no
  pipe size limit applies. The stop flag and 120 s end it.
- Only a development build looks for a missing program elsewhere, in
  `/run/current-system/sw/bin` and `/run/wrappers/bin`, never in the
  caller's `PATH` (`crates/exec/src/located.rs`).
- A closed stdin is how the helper notices that its UI is gone (a
  `kill -9` of the command line, a window that died): stdin is the only
  end the UI holds, pkexec execs the helper, and the helper sets no
  parent-death signal. It counts as a first signal: the running step ends
  on its own and no further step starts, because a pacman commit cut off
  halfway leaves files installed without their hooks. Nothing bounds a
  step that never ends once no UI is left, such as a program that waits
  for an answer: only root can still stop it. Every client keeps stdin
  open until the `done` event.
- The app runs one session per plan (`crates/services/src/apply/session.rs`).
  It starts the helper at the plan's first root segment, with the root steps
  of the whole plan and a gate before the first step of each later root
  segment. A plan that starts with user steps asks for no password until
  its first root step runs, and a declined first user step never starts the
  helper. The helper's `Waiting` is not shown in the Console. The app
  answers it with `Proceed` only after the user steps before the gate ended
  well, and only after `Waiting` came. Keys and resizes typed during a user
  step go to that step, never to the helper. When the plan stops early, the
  app sends `Cancel` to a helper at its gate, reads its `Done` and reaps it.
  A root step that fails ends the helper itself, as before.
- The secrets of every step in the request are sent with the request, so a
  password for a step behind a gate arrives before the first step runs. A
  missing one fails the whole request before the helper starts.
- Stdin of `apply` is a socket pair the app makes. The helper takes the
  caller from its `SO_PEERCRED` (`app/helper/src/read.rs`). Root, a system
  account and `nobody` are no caller. A pipe names none, so `InstallBuilt`
  fails.
- A stop sent while the password is asked lies in the helper's stdin before
  the helper starts. So the helper takes every answer that waits there
  before its first step (`answers` in `app/helper/src/main.rs`), and a right
  password after a stop runs nothing. This holds for a request of every size.
  One above the socket's buffer is still being sent when the helper starts to
  read. The app heeds commands meanwhile and keeps the end of the request's
  line back until the rest went. That end, the secrets and a stop go in one
  write (`crates/services/src/apply/session/request.rs`), so the helper never
  sees a whole request without the stop. The command line's first signal also
  kills pkexec while it asks, which works until pkexec turned root.
- SIGTERM, SIGHUP and SIGQUIT are counted as the command line's Ctrl+C
  (`toolbox_exec::Stops`): the first lets the running step end and starts
  no further step, the second interrupts the program, skips the rest and
  still runs the `Invocation::Always` part. A closed terminal sends SIGHUP
  to the helper directly. The handlers write a byte to a socket pair and a
  thread counts them (`stop_on_signals` in `app/helper/src/main.rs`).
  A query or a visudo check ends on the second. Programs run in their own session and
  never get the helper's signal. SIGINT is ignored, because Ctrl+C reaches
  the command line too, which answers `Answer::Finish`, then
  `Answer::Cancel` on the second press.
- A panic fails its step. The step's `Invocation::Always` commands still
  run after it, each from scratch. A panic in one of them fails that
  command alone and the later ones still run (`guarded` in
  `crates/exec/src/apply.rs`, `crates/exec/src/apply/tests/panics.rs`).
  The release profile keeps unwinding.
- `Answer::Input` above 64 KiB (`MAX_INPUT_BYTES`) is refused. The app
  splits pastes and strips control characters but tab and line breaks (`toolbox_terminal::encode_paste`). Input and
  output queues are bounded,
  so a stuck or flooding program never stalls the helper.
- The helper's normal dependencies hold no runtime, GUI, D-Bus, HTTP or
  `parking_lot`, dev-dependencies aside (`app/helper/tests/dependencies.rs`,
  `cargo tree --target all`).

### Rules `scripts/lint.sh` enforces

- `no-shell-command`: no `Command::new` of `sh`, `bash` or `/bin/sh`.
- `program-path`: `Command::new` takes an absolute path or a
  `toolbox_plan::procedure::Program`. The exceptions run as the user:
  `xdg-open` in `app/gui/src/links.rs`, `curl` in the xtask. The lint
  sees literals only: a program a probe or Diagnostics starts is a
  `Program` too. The user's own `$PAGER` and `$GARUDA_TOOLBOX_PAGER`
  (`crates/commands/src/pager.rs`) run as the user named them.
- `sudo-once`: only `crates/services/src/apply/launcher.rs` names `sudo`.
  The doctor takes `SUDO_NAME` from there.
- `tests-in-file`: no inline `mod tests {` below `src/`.

## Value objects

Every value of a request is a `toolbox-plan` type, checked again when the
request is decoded. Names follow a `--` in argv wherever the program takes
one. The rules with a reason the code does not show:

- No name starts with `-`, so no value reads as an option.
- `FullName`, `HomeDirectory` and `ShellPath` have no `:`, so they cannot
  add a field to `/etc/passwd`.
- `HomeDirectory` lies below `/home/` or `/srv/` (`HOME_ROOTS`).
  Elsewhere `usermod -d -m` would hand the user files in a tree root
  trusts, such as `/etc/systemd/system`, `/var/lib` or `/opt`. An existing
  account whose home lies elsewhere still reads, its home as plain text.
- GRUB values (`MenuEntryId`, `GrubPicture`, `GrubThemeFile`) have no `"`,
  `\`, `$` or backtick and are escaped by `toolbox_plan::quote`, because
  `grub-mkconfig` sources `/etc/default/grub` as root. `GrubPicture` and
  `GrubThemeFile` take only ASCII letters, digits and `_ . - / + @ , = :`,
  because `/etc/grub.d/00_header` writes them unquoted into `grub.cfg`.

`DeleteUser` carries the user id and home the account had when the removal
was asked for (`AccountMark`). The helper refuses when the name has another
id by now, or when the folder to delete is another one or no
`HomeDirectory`, which `userdel -r` would delete all the same. An account
whose id is no `UserId` has no mark and goes by the name and that rule alone.

It refuses too when another account has its home in that folder: by its
name, over a link, or over a bind mount. For the last one it compares the file
system and the path inside it from `/proc/self/mountinfo`
(`builtin/accounts/mounted.rs`), and a table it cannot read refuses the
deletion. A mount on the folder or inside it refuses it as well, since
`remove_tree` of shadow 4.20 crosses into it and deletes the files there.
The window and the CLI compare names only, and a dry run
runs no check.

The helper repeats what only the wire shows: `DeleteUser`, locking,
unlocking, `SetPassword`, `SetShell`, `SetHomeFolder` and `AddToGroup` of
`wheel` or `sudo` refuse a user id, `DeleteGroup` a group id outside 1000
to 60000 or another one than its mark, `CreateUser` and `SetShell` a shell
not in `/etc/shells`, `SetSystemLocale` a locale not enabled in
`/etc/locale.gen`, `SetHomeFolder -m` a taken target, and
`SetHomeFolder -m` and `CreateUser` with a chosen home one below any folder
everyone may write (the sticky bit too), because another user could place a
link there between the check and the move. A folder on the way that another user
owns, or that its group may write, is refused too. `SetHomeFolder -m`
also allows the account's own folders, since its user id is known there.
A new account (`CreateUser`) allows only root's folders.

usermod writes the new home into `/etc/passwd` before it moves, copies to
another file system, and deletes the old folder only after the whole copy
(`move_home` of shadow 4.20). So `RequireFreeHome` refuses a missing parent, a
missing old home and too little room, and `MoveHome` (`crates/exec/src/apply/home.rs`)
runs shielded from a cancel. After a failure it sets the old path again, unless
the copy has a file the old folder lacks: then usermod had begun to delete. It
deletes neither folder.

A run that ends behind that entry leaves an account that names the new home,
so `SetHomeFolder -m` carries the old one in `HomeChange::from`.
`CheckHomeMove` runs first and skips the step only when the account has the
new home, that home exists and the old folder is gone. While the old folder is
there the move stays an error that names both folders, and no file is touched.
An account that lives in a third folder by now is refused too. `from` comes
from the caller: it obeys the rules of `HomeDirectory`, and the helper calls
`lstat` on it and nothing else. Without it (a queue saved before the field, or
a home no `HomeDirectory` fits) a repeated move fails.

## Protected packages

`PROTECTED` in `crates/plan/src/protected.rs` lists the packages no page,
no command and no helper request removes. It is compiled in, so no
missing file can empty it.

- Every removal asks `features::packages::queue::may_remove` in
  `toolbox-core`: the package itself, then
  `protected::may_remove_with_cascade` over the whole queued batch, as
  one `pacman -Rns` takes it. The switches go through
  `features/toggles/guards.rs`, which checks the entry's `also` packages
  too. The CLI goes through the same functions. A new way to remove a
  package must ask them too.
- The cascade check needs the `PackageGraph` part. Without it no removal
  passes.
- A wish from the session bus or a saved queue meets the same checks in
  the `Guard::PackageRemovals` recheck (`features/packages/recheck.rs`),
  which drops it with a note.
- The helper refuses a `RemovePackages`, `DownloadPackages`, `MakeRoom` or `RemoveMakeDependencies` step
  that names a protected package (`Request::validate`). Before `-Rns` it asks
  `pacman -Rs --print` what goes, before the `-Rn` of `MakeRoom`
  `pacman -R --print`. The step fails when the answer holds a protected
  package or names none (`apply/targets.rs`). pacman refuses `--print` with
  `--nosave`.
- `RootAction::removed_packages` is the list `Request::validate` reads. A new
  action does not compile until it is named there, and
  `every_pacman_removal_runs_behind_a_check` fails for a `pacman -R` in an
  invocation without a check.
- Two more facts are named per action the same way: `asks`, whether a step
  waits for somebody to type (`--json` and a run without a terminal refuse
  it), and `fetched`, whether it downloads packages by name (the Console
  offers a system update when the mirror lacks one, `MirrorRetry`).
- `asks`, `fetched`, `removed_packages` and the secret slot stay four full
  lists on purpose, though one shared table would save about 350 lines. In a
  table with a "nothing special" default a new action compiles once it stands
  there, without anyone answering each question. A missed answer lets a
  removal pass the protected list or a run hang on a prompt. Do not merge
  them or add a `_` arm.
- `RemoveOrphans` runs `-Rn` in rounds until `-Qtdq` lists nothing new.
  Without `-s` each round removes only names the helper checked, so a
  protected package an orphan alone needed stays and is named in the
  Console.
- `cargo xtask catalog-validate` refuses a protected `also` package. A
  protected main package is allowed: its switch stays on.
- A pacman group name reads as a `PackageName`, and `pacman -R` takes every
  installed member. The app blocks it only because it is no installed
  package. In the helper only the previews above see the members, so a
  removal by asked names never runs without one.

## Swaps of repository packages

`DownloadPackages { packages, removed }` fetches `packages` into pacman's
cache before a later step removes `removed`.

- `pacman -Sw` ignores a conflict with an installed package, and resolves
  against what is installed. It would miss a dependency that `-Rns` takes
  along, or that the old package provides.
- So the helper asks `pacman -Rs --print` what goes and runs `-Sw` with
  `--dbpath /run/garuda-toolbox-helper.db`: links to the entries of
  `/var/lib/pacman/local` that stay and to `sync`
  (`crates/exec/src/apply/download.rs`). Nothing is written through the
  links, and they are deleted after the download.
- `Request::validate` checks `removed` against the protected list, and the
  step fails before the download when a protected package would go along.
- A stop waits for both steps once the removal started: they run shielded,
  and no finish ends the plan between them
  (`crates/exec/src/apply/swap.rs`). `RootAction::refills` names the pairs.
- The install that follows takes the packages from the cache. pacman
  fetches a package without a signature again where `SigLevel` asks for
  one, so an unsigned repository needs the server twice.
- `-Sw` checks no conflict with a package that stays. The queue refuses
  such a swap at the click, also for what the new package pulls in
  (`crates/core/src/features/packages/clash/needs.rs`), as the install
  would fail after the removal.

## AUR installs

paru resolves and fetches, `makepkg` builds as the user, the helper
installs what was built (`crates/exec/src/aur.rs`). The request carries a
`BuildRun` and package names, never a path.

A plan with a build of the split path starts with the `ReviewAur` user step,
so a declined review stops it before any root step and the password is never
asked for. It ends with `RemoveMakeDependencies`, which names only
dependencies nothing requires and never a protected package: the builder
drops those names (`toolbox_plan::protection`) before the request is made,
and the helper refuses a request that names one anyway.

The build is the `UserBuiltin::BuildAur` step, run by the app only
(`crates/exec/src/aur/build.rs`). The helper runs `RootBuiltin`s, so a user
step does not compile there.

- `makepkg` runs as the user in `~/.cache/garuda-toolbox/aur-clone/<base>`
  (`AUR_CLONE`, the app's own clone, not paru's), with
  `PKGDEST=~/.cache/garuda-toolbox/aur-built/<run>` and the arguments
  `-f -C` (`MAKEPKG_ARGS`). It never gets `-s`, `-i`, `-c` or `-r`, so
  no step of it calls sudo or pacman. `app/helper/tests/arch/aur.rs` runs
  the real `makepkg` with these flags.
- The build refuses a clone that is not the reviewed one: its `HEAD` must
  equal `refs/garuda-toolbox/reviewed`, and every file of that commit must be
  a plain file whose bytes on disk are the bytes git holds
  (`unchanged_since_review`, `Git::files_are`, `crates/exec/src/aur/review.rs`).
  The files are hashed as they are (`git hash-object --no-filters`). git's own
  status is not asked, since it trusts the checkout. Untracked files, such as
  downloaded sources, do not count. Nothing starts otherwise, and the step
  names the base.

### Which path, and the sudo rule

- The split path (`Waiting`, then `Built`) needs `AurRoute::Accepted`, the
  helper's answer for the calling user's build folder. `Refused(kind)`
  queues paru's own path (`InstallAur`, `paru --sudo pkexec`). A missing
  part refuses the click as unread, so nothing is queued on a guess.
- `update --aur` takes the split path for outdated packages
  (`upgrade::upgrade_path`), else `UpgradeAur`. The window's Home button does the
  same (`upgrade::start`, the orders read by `Packages::read_upgrade`), and so
  does Maintenance's `aur-upgrade` on the command line
  (`aur_upgrade::of_system`). The review comes before the system upgrade.
- A conflict with an installed package refuses the split path before the
  queue changes, and names the installed package. It reads the copy's
  `conflicts` by name, so `yay<2` is judged as `yay`, which can refuse a
  case pacman would allow. The old path is not checked: paru asks the user
  itself.
- The command line starts the helper through sudo only where pkexec cannot
  ask on a terminal (`root::through_sudo`). The helper finds the caller from
  the peer of its stdin, and sudo keeps that socket (verified with sudo
  1.9.17p2, checked by the Lima `aur` suite). The app does not use this for
  the split path. Under sudo:
  - a new AUR install queues the old path (the route part is marked
    `RouteKind::ThroughSudo`, `root::sudo_route`).
  - a queue with a `Waiting` build stops before any order is read
    (`ready::sudo_waits`), since its build needs the window or a polkit
    agent.
  - a split plan never falls back to sudo at run time
    (`apply::split_build`): when pkexec refuses it, the plan ends.
- The review always asks. `--yes` does not skip it, and `--json` refuses a
  plan with a review before any step runs.

### The review

`ReviewAur` is a user builtin that runs before any root step of an AUR
plan (`crates/exec/src/aur/review.rs`, runner in
`crates/exec/src/pty_runner/console.rs`). One step reviews every base of the
plan: fetch all, show all, ask once.

- The route check of the build runs first (`route_from_home`), then
  `~/.cache/garuda-toolbox/aur-clone` is made with mode 0700. It holds what
  the user reviewed and what makepkg runs, so nobody else may write it.
- `paru -G -- <bases>` runs in that folder as the user. It is captured, not
  attached to a terminal, since it asks nothing. Its stdout and stderr name
  AUR packages and versions, which is outside text, so they go through
  `OutsideText::keep_lines` before the Console shows them. A fetch that prints
  more than 64 KiB is stopped and fails the step. A cancel, a finish or the
  stop flag stops it while it runs.
- paru keeps the user's environment (`Environment::Inherited`), unlike git.
  It finds its config and cache through `HOME` and `XDG_*`, which a clean
  environment would hide. Nothing it does is a diff, so its output is not
  hardened the way git's is.
- Each base then needs a plain folder with a `PKGBUILD` and a `.git`
  folder, reached without a link. Otherwise the step fails and names the base,
  and nothing is asked.
- On a clone that exists, `paru -G` only fetches: `HEAD` and the files stay
  where they were. The review moves the clone to the fetched commit
  (`refs/remotes/origin/HEAD`, `git reset --hard`) and then checks the files
  as the build guard does. A link among them fails the step.
- Every git run reads the attributes from the empty tree (`--attr-source`).
  A `.gitattributes` of the repository can then not make a checkout write
  other bytes than git holds and the review shows, through
  `working-tree-encoding`, a filter or a line ending rule.
- The shown state is the fetched commit, resolved once to a commit id. Against the app's
  own ref `refs/garuda-toolbox/reviewed` it shows the diff (`from` the ref,
  `to` `HEAD`). With no ref it shows every tracked file (the diff from git's
  empty tree). With `HEAD` equal to the ref it says "no change since the last
  review". paru keeps no marker of its own, so the ref is the app's.
- The git argv (`crates/exec/src/aur/review/git.rs`), each part for a reason:
  - `--no-pager`: a pager named by `core.pager` never runs.
  - `-c core.hooksPath=/dev/null`: `update-ref` runs the
    reference-transaction hook of the clone otherwise.
  - `-c core.fsmonitor=false`: a program named by the config runs on any
    command that reads the worktree (the build's guard does).
  - `diff --no-ext-diff`: `diff.external` and a driver's `command` run a
    program. The user's own `diff.external` (difftastic) ran here before this
    flag.
  - `--no-textconv`: a `textconv` filter that `.gitattributes` names runs a
    program to make the text shown.
  - `--text`: `-diff` or `binary` in `.gitattributes` made `PKGBUILD` show as
    "Binary files differ". Verified with git 2.56. So every file's text is
    shown, through the sanitiser below.
  - `--no-color`: no colour codes in the text.
  - `--` before the revisions: no path or revision confusion.
  - Environment: the clean one (`Environment::Clean`, no `HOME`), with
    `GIT_CONFIG_GLOBAL=/dev/null` (the user's `~/.gitconfig` and XDG config
    are not read), `GIT_CONFIG_NOSYSTEM=1` and `GIT_ATTR_NOSYSTEM=1`.
- The text is kept with `OutsideText::keep_lines`, so escape sequences,
  carriage returns and bidi overrides never reach the Console. Only line
  breaks and tabs stay.
- Cap: one base's diff may hold at most 256 KiB (`DIFF_CAP`). A real
  PKGBUILD with a few patches is some kilobytes, so 256 KiB leaves room. A
  larger diff fails the step with the base's name and asks nothing, since a
  cut diff is no review.
- The window's Console keeps 100 000 lines above its screen while the
  review step runs (`REVIEW_HISTORY_LINES`), 5000 otherwise. A review that
  fills them may have lost its start, so the app cancels the plan, hides
  Continue and says why. On the command line the user's own terminal
  decides what stays in sight.
- The question is printed after a drain of the answers, so keys typed while
  the text was shown cannot answer it. Only `y` or `Y` followed by Enter
  continues. Enter alone, anything else, `Answer::Cancel`, `Answer::Finish`,
  a closed channel or the stop flag declines: the step ends `Cancelled`, the
  ref does not move and the plan stops. The `Console` buttons of a later
  step send the same keys: Continue sends `y` and Enter, and it is never the
  default button, so Enter in the terminal does not approve a build. It
  shows only while the review step runs (`StepKind::Review`).
- Yes sets the ref of every base to the commit id that was shown, not to
  the `HEAD` at the time of the yes. A commit that lands in the clone after
  the show is therefore not reviewed, and the build refuses it.
- The helper has no console, so it fails the review (`NEEDS_RUNNER`).
- The argv and environment of every git run come from one pure function,
  `invocation` (`git.rs`). Tests pin the exact list and check that `HOME`,
  `XDG_CONFIG_HOME` and `GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_*` are absent. A
  test runs a plain `git diff` with the variables replaced by a user config
  that names a diff program, and that program runs. So the variable is what
  keeps the user's config out.

### Orders and the build

- A `Waiting` wish holds Apply in the window and in `queue apply`
  (`Refusal::OrderWaits`), so no plan of it runs. Every apply reads the
  orders of all queued builds again before its plan, so an order from an
  earlier read never builds. A build whose order does not come back stays
  `Waiting` and stops the apply. [The review](#the-review) is the only defence
  against a hostile package, and it runs before the first root step.
- An order is read by the app itself (`paru -Po`), never taken from a saved
  file or a queue edit. `AurWish` writes a `Built` wish as `waiting` and
  reads a `built` form as `Waiting`, so an order from outside plans no root
  step (`crates/core/src/domains/aur.rs`).
- A cancel or a finish that comes while a step runs ends the plan after that
  step, also when the step ends well (`Run::stop_asked`,
  `crates/services/src/apply.rs`). The helper gets its cancel at the gate, so
  no root step behind a build runs after "stopping after this step".
- The clone folder must be a folder reached without a link below the
  home. Otherwise the step fails and names the folder, and nothing starts.
- The user side builds in the home `/etc/passwd` names (`home_below`), not
  in `HOME`, as the helper stages from there.
- The route from the home to the run folder's parent is one check,
  `route` in `crates/exec/src/aur/route.rs`. The helper's stage and the
  user-side build both run it, so both refuse the same setups with the
  same reason. It refuses an account without a `/etc/passwd` entry, a
  home that is missing, a home or `~/.cache` that is a link or no
  folder, a folder on the way that is not the caller's own, and a folder
  on the way that group or others may write. `~/.cache`,
  `garuda-toolbox` and `aur-built` that are missing are fine, as the
  user-side build creates them. Root never creates one. A link or no
  folder there is refused.
- The user-side build runs it before it creates anything, so a
  group-writable `~/.cache` fails the build step with its reason.
- The user-side build makes the missing folders with mode 0755, so the
  helper's check of each folder passes under the usual umasks (022, 002,
  077). The run folder is made, then set
  to 0700 whatever the umask.
- A run folder that already exists is reused. `-f` rebuilds over its
  package files.
- The package files get their mode from makepkg's umask, so makepkg runs
  with umask 022 (`MAKEPKG_UMASK`, set by `PtyCommand::umask` in the child
  between fork and exec). The app keeps its own umask. A file is therefore
  0644 whatever the user's umask, and the helper's check (`stage`, which
  refuses group or other write) accepts it. Test:
  `a_package_file_is_accepted_by_the_helper` in
  `crates/exec/src/pty_runner/tests/build.rs`.
- Before each build the app removes the run folders of `aur-built` that
  are older than a day. Nothing is followed. A run folder that holds more
  than regular files, or a link, stays.
- After a plan that ended well the app removes the run folders whose
  packages it installed (`remove_installed`), as the user and never as
  root. After a failure they stay, as the old package may be gone by then.

### The store and the install

- The caller is the peer of stdin ([The helper](#the-helper)). The home
  is the one `/etc/passwd` names for it.
- The run folder `~/.cache/garuda-toolbox/aur-built/<run>` is reached
  from the home without following a link. Every folder on the way and
  every file must be the caller's own and not writable by group or
  others.
- A file is matched by the package name in its file name, ending in
  `.pkg.tar` and nothing or a known compression. A `.sig` beside it is no
  package. Each package needs exactly one file.
- The helper holds an exclusive `flock` on the store
  `/var/cache/garuda-toolbox/aur` from before the stage until pacman
  ended. A second helper fails its step (`StageError::Busy`) and touches
  nothing. The store is 0700: whoever can open a folder can lock it, and a
  lock held by any user would keep every install out.
- Before each stage the helper empties the whole store, other runs'
  folders too. A store entry
  that is no folder, or a run folder that holds anything but regular
  files, fails the step. Nothing is followed or recursed into.
- Every package file is opened and checked before the first copy is made,
  and the copy reads that same open file. A refusal leaves nothing in the
  store.
- The files are copied into root's `/var/cache/garuda-toolbox/aur/<run>`
  (0644) before `pacman -U`, so no file can be swapped after the check.
  The run's folder is removed after pacman, whatever pacman did.
- `InstallReason::Keep` passes no `--asdeps` or `--asexplicit`, so an
  upgrade keeps the reason pacman has.
- The packages of one pkgbase are installed in one `pacman -U`, since pacman
  moves a file between them, or takes a version pinned between them, only
  inside one transaction. Where they have different reasons, the install
  sets none and `RootAction::MarkDependencies` (`pacman -D --asdeps --`)
  marks the new dependencies afterwards.

### Dependencies of a build

- `InstallDependencies` runs `pacman -T` first and passes only the names
  it prints to `-S --asdeps`, so an installed package keeps its reason.
  Each line must be a `PackageName` it was asked about. Only this query
  takes exit 127 with names as an answer (`QueryKind::Deptest`).
- `MakeRoom` runs `pacman -Rn` for what a finished build replaces, right before
  its `InstallBuilt`. Without `-s` a dependency both packages need stays. A
  name may still be a group, so the names `pacman -R --print` resolves are
  checked first ([Protected packages](#protected-packages)). What the old
  package alone needed joins the names of `RemoveMakeDependencies`.
- `RemoveMakeDependencies` removes the make dependencies of a build after
  it. It runs `pacman -Qdtq -- <names>`, then `pacman -Rn --noconfirm --`
  with the names it printed, and nothing else. Each printed name must be
  asked about, a `PackageName` and unprotected, or the step fails and
  removes nothing (`QueryKind::Orphans`, `apply/targets.rs`).
  - Exit 0 with names: those are removed. Exit 1 with no output and no
    error, or with only `was not found` errors for asked names: nothing is
    removed and the step succeeds. Exit 1 with names needs such an error
    line, since pacman prints the orphans beside a missing name. Any other
    exit or error fails the step.
  - It removes only installed dependencies that nothing requires. An
    explicitly installed package is never listed, and a package that
    another one lists as optional stays, because `-Qdtq` leaves out what
    `-Qdttq` would list. A name that another package still requires makes
    pacman refuse, and the step fails with pacman's words.
  - Never `-s` or `-Rns`: `-s` also removes the dependencies that the
    removed package alone needed, and those would need the check that
    `RemovePackages` makes first (`pacman -Rs --print`). `-Rn` takes
    nothing along, so the protected list is the only check.
  - Protected names are refused when the request is validated, before any
    step runs, and again when the query answers.

### Limits of the AUR path

- Downloaded sources are not reviewed. The review covers the build files in
  git, not what makepkg downloads later. A `SKIP` checksum, or a download
  that changes after the review, is not covered.
- Files left in the clone by an earlier build are used by makepkg. The build
  guard ignores untracked files by design, so a leftover source or package is
  not reviewed.
- The helper does not look inside a package. Whoever passed the password
  installs what that user built.
- A symlinked `~/.cache` or `/home` is refused.
- An account without an `/etc/passwd` entry (systemd-homed, LDAP) is
  refused, and so is a system account (uid below 1000), by the one rule of
  `toolbox_plan::Caller::new` the helper uses too. The app then plans the
  old `paru --sudo pkexec` path for it, as it does for every refused route
  (`AurRoute::Refused`).
- A copy has no size limit, as pacman's own cache has none.

The refusals are proven by `app/helper/tests/arch/aur_refusals.rs` (a
pipe, a group-writable run folder, a linked `~/.cache` or package file, a foreign
owner, an uid without an account, a busy store, a corrupt package) and, for a
symlinked `~/.cache` on a terminal, by the Lima `aur` suite.

## Files the helper writes

- Through `toolbox-exec`'s `secure` module only: folders opened with
  `openat2` and `RESOLVE_NO_SYMLINKS | RESOLVE_BENEATH`, atomic replace,
  mode 0644. No fallback for kernels without `openat2`.
- An edit of a system file goes through the value `secure::read_text`
  gives, which writes back into the file it read. `replace_unread` and
  `remove_unread` are for whole files, whatever they hold.
- A change whose folder cannot be synced fails its step, and the Console
  says that the file is changed but may not survive a power loss
  (`secure::SaveError`, `FileChange::Unsynced`). A backup that is a
  copy and cannot be synced stops the write before it. A backup that is a
  hard link shares the one sync after the rename.
- `RemovePartialDownloads` deletes only real folders named `download-` plus
  six letters or digits right in `/var/cache/pacman/pkg`, reached without
  a symlink. It unlinks what lies directly in them, links included, and
  never goes deeper. While a process has pacman's lock or a file in such a
  folder open, all stay (`checkupdates --download` holds another lock).
  When the open files of a running process cannot be read, this step and
  `RemoveDatabaseLock` fail.
- A file that is not UTF-8 fails the step untouched. A missing
  `/etc/default/grub` is never created.
- `SetWifiBackend` and module load or unload restart NetworkManager as
  `Invocation::Always`, so an apply never leaves the machine without
  network management.
- `dkms install` runs the module's own build scripts as root, as
  installing its package did. `ChrootInstallation` gives a root shell in
  the installed system, behind the same password as every apply.

## Secrets

Account passwords and LUKS passphrases.

1. The dialog checks the text when a field changes and builds the
   `toolbox_plan::Password` it sends on confirm, never once per frame. On
   close it empties its fields and drops egui's state of them, undo
   history included (`widgets::forget_text`). The CLI reads it on
   `/dev/tty` without echo or with `--password-stdin`, never from
   arguments.
2. `Password` has no `Display` or `Serialize`, `Debug` redacts it, its
   bytes are overwritten on drop. At most 512 bytes, no control character.
3. It sits behind `#[serde(skip)]` and never enters the `ChangeSet`, the
   saved queue or the Changes popover.
4. After the request line the app writes `secret <step> <password>` per
   step that needs one. The helper reads them after the root check,
   overwrites its buffer, and rejects a missing, misplaced or invalid
   line without quoting it. Its stdin buffer (`WipingReader`) overwrites
   each byte once it is consumed.
5. `chpasswd` and `cryptsetup open --key-file -` get it as
   `Invocation::Feed`: pipes, no PTY, which would echo. Output is scrubbed
   of it. A fed program gets no cancel and dies after 120 s.
6. Logs carry the step count, never argv of a secret step or a secret
   line.

Limits: the dialog's text field and the copies egui makes while it
edits are freed, not overwritten. Each lives only as long as its
process.

## Reads

`garuda-toolbox-helper read <kind>` takes one
`toolbox_plan::protocol::ReadKind`, never a path. Polkit lets it run
without a password.

- `shadow-locks`: user names and locked flags, never a hash. The buffer is
  overwritten before the answer. Only accounts of uid 1000 to 60000 and
  the caller's own. The caller is the peer uid of stdin, a socket pair the
  app makes (`Policy::identified`). Any other stdin, root, a system
  account and `nobody` are refused. `!` and `*` count as locked.
- `grub-menu`: titles, ids and the kernel package of each `linux` line, at
  most 1000 entries, never the password hash or the kernel command line.
  Only the branches of the running firmware count (`/sys/firmware/efi`, as
  the app's own read).
- `sdboot-menu`: the settings of `loader.conf` and the ids, titles and
  kernel releases of at most 256 entries on the ESP. The helper finds the ESP
  in the mount table and reads only a UKI's header and its `.osrel` and
  `.uname` sections, and runs no program.
- `sdboot-default`: the one kind that runs a program in `read`. It runs
  `/usr/bin/bootctl list --json=short` as root with no other argument,
  for at most 10 seconds, and answers only the id of the entry bootctl
  marks as the default (`default_only`): the other fields of an entry
  hold the kernel command line, and what bootctl wrote to stderr is
  dropped. No other program may join this kind, and no
  other kind may run a program in `read`.

`garuda-toolbox-helper logs <kind>` (`dmesg`, `journal`) is a separate
first argument with a password, so no log is ever reachable through
`read`. A test fails when a program-running kind belongs to `read`, except
`sdboot-default` (`no_kind_that_runs_a_program_belongs_to_the_password_less_command`).
Program, arguments and environment are constants. The app asks the helper
only after its own read was denied. Where the ESP is readable, the app runs
the same `bootctl` command as the user (`crates/system/src/boot/sdboot.rs`),
so no password is asked for the default there.

## Config files

Root-owned files are edited as a private copy and written back by the
helper. No editor runs as root.

- A path is a `ConfigFilePath`: absolute, ASCII without a control character, no empty,
  `.` or `..` part, below `CONFIG_ROOTS`, never below
  `WITHHELD_CONFIG_FILES` and never with a part containing one of
  `WITHHELD_CONFIG_NAMES` (`.netdev`, so copies such as `.bak` or
  `.pacsave` too; WireGuard keys in `/etc/systemd/network`)
  (`crates/plan/src/config_file/path.rs`). A new file that holds a secret
  goes on one of those lists. `/boot/grub` is no root: `grub.cfg` may hold
  the hash of a GRUB password, and `grub-menu` hands out only its titles
  and ids.
- A write must also pass `ConfigFilePath::is_writable`
  (`crates/plan/src/config_file/writable.rs`). `toolbox-catalog` refuses a
  writable entry missing there, `catalog-validate` a line no entry needs.
  The one exception is a merge of pacman's copies: `ResolveMerge` writes
  any backup file pacman lists, also one outside the table
  ([Merges](#merges-of-pacmans-copies)).
- A fetch must also pass `ConfigFilePath::is_readable`: the write table or
  `READABLE_CONFIG_FILES` and `READABLE_CONFIG_FOLDERS`
  (`crates/plan/src/config_file/readable.rs`). That file is generated by
  `cargo xtask catalog-readable` from the `read_only` entries, and its
  `--check` fails when it is stale. The asked path is checked before any
  look at the file (exit 2), the real path after the links (`outside`).
  The deny list stays the second check.
- A `read_only = true` entry is a view only. The helper refuses a write,
  except a merge of pacman's copy of it.
- `toolbox_exec::config_file::resolve` follows symlinks by hand (at most
  40). The asked path, every followed link and the result must each be a
  `ConfigFilePath`. A dangling link or a circle is refused.
- The real path's folder opens with `openat2`, the file with `O_NOFOLLOW`,
  so a link swapped in meanwhile ends the request. Only a regular UTF-8
  file of at most 1 MiB without NUL.
- `garuda-toolbox-helper fetch <path>` is the one command that takes a
  path, so it has its own polkit action. The app asks it only after its
  own read was denied.

The edit:

1. The copy goes into a new folder of its edit,
   `$XDG_RUNTIME_DIR/garuda-toolbox/edit/<pid>-<random>/` (folders 0700,
   file 0600, `O_EXCL`, a symlinked `edit` refused). The end of the edit
   removes the folder with all an editor left in it. An edit that was not
   saved is kept until the next login (`EditFolder::keep`), and the next
   edit or start removes the folders of processes that are gone.
2. The editor is one `toolbox_plan::Editor`, run as the user from its
   fixed path, else from the user's `$PATH`. That lookup is safe only
   because it runs as the user. `toolbox_exec` does it only for a user
   step (`Environment::Inherited`). A root step always gets the fixed
   path, even for an editor. `$VISUAL` and `$EDITOR` pick an `Editor` by
   name and are never run.
3. `WriteConfigFile` resolves again and refuses unless the real path
   passes `is_writable` too (`WriteError::NotWritable`). Decoding checked
   only the asked path, and a link in a writable folder may lead to a
   `read_only` file.
4. It fails unless the file still has the original `Fingerprint`, backs
   it up to `/var/lib/garuda-toolbox/backups/` (0600) and replaces it with
   its old owner, group and mode. A missing file is never created.

Limits: no syntax check. Extended attributes and ACLs are not kept.
A change by another writer between the last read and the rename is lost.

A catalog `HomePath` file is edited the same way, but nothing runs as
root: `UserAction::WriteHomeFile` is a builtin in the app, never in the
helper, which has no home. It follows symlinks, checks the `Fingerprint`,
backs up to `~/.local/state/garuda-toolbox/backups/` (0700 and 0600) and
keeps the mode. A missing file is never created.

### Merges of pacman's copies

`RootAction::ResolveMerge` (`crates/plan/src/merge.rs`, `crates/exec/src/merge.rs`):

- `MergeCopy`: a `ConfigFilePath` ending in `.pacnew`, `.pacsave`,
  `.pacsave.N` or `.pacorig`. Withheld files never qualify.
- The helper reads `%BACKUP%` of `/var/lib/pacman/local/*/files` itself
  and refuses a file no package lists.
- No symlinks. Both `Fingerprint`s must match what the user compared.
  A file that has the wanted text already, as after a run that was cut off
  behind its write, only loses the copy, whose fingerprint must still match.
- `.pacsave.N` can only go. A merged text needs the file in use
  (`MergeChoice::fits`, checked on decode).
- Writes go through `write_real` (backup, owner and mode kept). A copy
  without its file is renamed in with `RENAME_NOREPLACE`.
- Text that takes the place of `/etc/sudoers` or a file directly in
  `/etc/sudoers.d/` passes `visudo -c -f -` first, after the fingerprints
  and before the write or rename (`MergeResolve::syntax_check`). Keeping
  the current file runs no check.
- A refused text or a missing `/usr/bin/visudo` fails the step. Both
  files stay untouched.
- A merge does not ask `is_writable`. By design it writes every backup
  file pacman lists, also `read_only` ones and files outside the write
  table, such as `/etc/sudoers`, `/etc/passwd` and `/etc/group`.
- `fetch` hands out copies and their backup files under the same check
  (`is_fetchable`).
- `SnapshotBeforeMerges` runs snapper only where it and
  `/etc/snapper/configs/root` exist. A snapper that fails is reported as
  skipped with a warning and the merges go on, as the backup folder keeps
  the previous files.

## User config edits

Catalog `user-*` checks (`UserAction::EditUserConfig`) run as the user in
the app, never through the helper.

- The file is a `HomePath`: relative to the home, no `..`, `.` or empty
  part, no control character.
- INI groups, keys, values and JSON keys are `ConfigWord`s: no `[`, `]`,
  `=`, `#` or line break. A click takes paths and words from the catalog.
  A change from the saved file or the session bus is dropped unless a loaded
  catalog offers it: the same file, content, restarts and reload under the
  entry it names (`features/toggles/recheck.rs`).
- The edit is computed in `toolbox-plan` and written atomically, the mode
  kept. A file the edit does not understand fails the step untouched.
- The only follow-up is a restart of catalog user units or a `reload` from
  a closed list.

## Boot repair

One action, `RepairBoot`, offered on the live ISO or with `--boot-repair`.
Devices are `toolbox-plan` values. The mount root and the mapper name are
constants (`crates/plan/src/repair.rs`). `toolbox_exec::preflight` runs
before the first step and again before `grub-install`. It refuses unless:

- every device is a block device of the expected kind (from `/sys` and
  udev data), the ESP is `vfat`, a locked root is `crypto_LUKS`,
- UEFI has `/sys/firmware/efi`,
- no target lies on a disk the running system has mounted (LVM and LUKS
  count),
- no mount is left below the repair folder.

The mount root is made without following a symlink. `grub-install` runs
without `--force`. Unmounting and `cryptsetup close` are
`Invocation::Cleanup`: each names the index of the mount or unlock it
undoes and runs, even after a failure, only when that one succeeded. So
a repair that stops early never reports a leftover it did not make.

### Boot repair runs the installed system's own programs as root

`grub-install`, `grub-mkconfig`, the initramfs builder, `bootctl` and
`kernel-install` run from the chosen disk through `chroot`, with the live
system's `/dev`, `/proc`, `/sys` and `/run` bound in. Whoever could write
to that disk runs code as root. The repair trusts the disk the user picks
and cannot check it. What keeps the rest of the disk out:

- The root and the ESP are mounted `nodev,nosuid`, so a device node or a
  setuid program on the disk does nothing outside the `chroot`. The binds
  keep the options of the live system's mounts.
- A bind target that is missing or a symlink stops the repair before the
  bind (`Lacking::BindTarget`).
- Every `umount -R` takes `--no-canonicalize`, so a `dev` that is a
  symlink to `/dev` never makes the cleanup unmount the live system's
  `/dev`.
- The disk's `/etc/fstab` and `/etc/kernel/install.conf` are read with
  `secure::read_regular`: no symlink, FIFO or device, at most 1 MiB.
- Every file name the `secure` module takes is a plain name: no `/`, not
  empty, `.` or `..`.

## Polkit

| Action                          | Active session    | For                   |
| ------------------------------- | ----------------- | --------------------- |
| `org.garudalinux.toolbox.apply` | `auth_admin`      | `helper apply`        |
| `org.garudalinux.toolbox.read`  | `yes`             | `helper read <kind>`  |
| `org.garudalinux.toolbox.logs`  | `auth_admin_keep` | `helper logs <kind>`  |
| `org.garudalinux.toolbox.fetch` | `auth_admin_keep` | `helper fetch <path>` |

- Policy: `data/org.garudalinux.toolbox.policy`, tested by
  `app/helper/tests/policy.rs`. Each action matches the helper path and
  `exec.argv1`. Inactive and remote sessions get `auth_admin`.
- `apply` asks every time. A kept answer would let a later start of the
  helper change the system with no password, inside the minutes polkit
  keeps it. A plan is one helper start, so the keep saved one password
  between two Applies and nothing else. The read-only `logs` and `fetch`
  keep theirs.
- A new root action never gets a password-less rule.
- A development build runs the helper from `target/`, which no action
  names, so pkexec asks every time.
- pkexec's own text prompt fails with the right password on polkit 127
  and 128 (polkit-org/polkit#686) and leaves a failed
  `polkit-agent-helper@` unit each time, so pkexec always gets
  `--disable-internal-agent`. The command line, when `/dev/tty`
  opens and its process group is the terminal's foreground group
  (`tcgetpgrp` equals `getpgrp`, also with standard input from a file), runs
  `/usr/bin/pkttyagent --process <own pid> --fallback --notify-fd 1` as
  the user before its first pkexec
  (`crates/commands/src/agent.rs`, `toolbox_system::Pkttyagent`). It
  waits until pkttyagent closes its standard output, which it does once
  polkit registered it, at most 30 seconds. Ctrl+Z stops the question,
  and after `fg` the command line switches the echo off again
  (`crates/commands/src/suspend.rs`), which pkttyagent does not. pkttyagent
  would turn the echo on at Ctrl+Z before the command line can read that it was
  off, so it starts with SIGTSTP blocked (`toolbox_pty::block_ctrl_z`). The
  command line stops it with SIGSTOP, waits until it rests, reads the modes and
  then stops itself. An inherited ignored SIGINT gets its default back before
  the agent starts (`toolbox_pty::heed_interrupt`), else Ctrl+C turns the echo
  on and the question stays. The agent
  gets SIGTERM when the command ends and as its parent-death signal. It
  starts with SIGQUIT ignored (`toolbox_pty::ignore_quit`), since Ctrl+\ reaches the whole
  foreground group and would end it with a core. Missing, refused or
  late, it is logged at warn and pkexec runs all the same, since the agent
  of a desktop session may ask. When none does, the change ends with exit
  code 6 (`apply/attempt.rs`), without the sudo fallback. No agent starts
  through sudo, in a dry run or in the window. In the background the agent's read of the
  terminal stops the whole process group with SIGTTIN, also when no
  password is needed, so a background job starts none.
- pkexec is `/usr/bin/pkexec`. A development build also takes a root-owned
  setuid `pkexec` from `PATH`. `toolbox_system::pkexec` classifies every
  refusal. It starts without `SHELL`: pkexec refuses to run when that names a
  program `/etc/shells` does not list or the file cannot be read, and skips the
  check when it is not set. The `pkexec` paru starts itself on its old path
  still gets the user's.

### Sudo on the command line

The command line may start the same helper with `sudo -- <helper> apply`
(or `read`, `logs`, `fetch`): argv, `--`, no shell.

- Only on a terminal (stdin and stdout), never in the window.
- Only when pkexec cannot ask: missing, not setuid root, no polkit agent,
  or broken. Not when the command's own text agent did not start.
- Never after a closed dialog or a wrong password.
- The helper validates as always. sudo only replaces the password
  question.
- Under sudo the AUR split path is not used at all: see
  [Which path, and the sudo rule](#which-path-and-the-sudo-rule).

Code: `crates/commands/src/root.rs`, `crates/services/src/apply/launcher.rs`.

## Text from outside

Package descriptions, wiki text, unit descriptions, feeds, program output
and server answers are untrusted.

- egui draws them as plain text. Nothing becomes a link, image or style.
  Banners show the app's own words, the outside value beside them.
- Hidden characters (controls, bidi overrides and marks, zero-width
  characters) go through `toolbox_text::is_hidden` and `plain`
  wherever outside text is kept or printed. New outside text does too.
- `links::open` takes only a `toolbox_plan::WebUrl`, and `links::open_file`
  opens `file://` links of catalog home files. `WebUrl::new` and its
  `Deserialize` take `http://` or `https://` with a host that starts with
  a letter or digit or is an IPv6 address in brackets, no name before
  an `@`, no `%` in the host, no port above 65535, no whitespace or
  hidden character, 2048 bytes at most. Text that is none shows as plain
  text. The app's own addresses are `WebUrl::from_static` in a `const`,
  which does not compile for a wrong one. `Debug` shows the scheme and
  host only, as the rest can hold a key. The catalog takes `https`
  with an ASCII host only (`entry_url`).
- `toolbox_pty::styled_lines` reads only SGR colour and bold of program
  output and drops every other sequence. Copy (also of a selection in the
  terminal), share and upload clean
  as `OutsideText::of_output`, which a copied report meets after
  `toolbox_pty::strip_ansi`. It makes a line break of a lone carriage
  return, U+2028 and U+2029. It keeps a zero-width joiner only between
  two characters that are neither ASCII nor a letter or digit, as inside
  an emoji, and a variation selector (U+FE00 to U+FE0F) only after one,
  or in a keycap emoji. Other views keep the selectors.
- `redact` does that cleaning itself, whatever text it gets, so it gets the
  plain text of a program. It marks each dropped character first
  (`toolbox_text::with_seams`) and looks for every value twice: in the
  marked text, and without the marks, where a value reads whole and a mark
  still ends a word. A report comes through `toolbox_pty::cut_ansi`, so an
  escape sequence leaves a mark too. An internet address is still missed
  when one mark stands inside it and another is all that parts it from a
  digit or letter.
- All values are looked for in the same text and written over at once
  (`both_ways`). Where two overlap, both go under the stand-in of the
  longer one, so no part of a value stays.

### The session bus

Any process of the user can call the window's `org.garudalinux.toolbox`
name. It gains nothing the user's own files do not give: the queue is the
user's, and an apply still asks for the password.

- `org.freedesktop.Application`: names are `PageName`s, tokens visible
  ASCII of at most 1024 bytes. `Open` is refused.
- `org.garudalinux.toolbox.Queue`: `Edit` takes JSON of at most 256 KiB
  and decodes it as a `QueueEdit` (`crates/services/src/queue/edit.rs`).
  Anything that does not decode into its domain's value objects refuses
  the whole edit. Each wish then meets the guards its `Domain::GUARDS`
  names, as one of the saved file does. A mask or an "At boot off" of a unit
  the session lives on stays queued, and Apply asks about it, whichever way it
  came in ([architecture.md](architecture.md)). A system update takes the
  program that is installed.
  An AUR order never comes in through an edit: a `built` wish decodes as
  `waiting`.
  A wish may carry the outcome of a run, since `queue apply` records a
  failed change this way while the window is open. A forged outcome
  changes only how the list marks the change.
  At most 64 questions wait for the app (`instance::WAITING_ASKS`), the
  next is refused as `too-many`. Every edit that lands shows a toast.
- `com.canonical.dbusmenu` (the global menu, `crates/appmenu`) runs on its
  own connection under its unique name. An event only runs the action of
  an enabled item it names, and no item applies the queue: File opens
  the review. Clear asks in the window first.
- Nothing on the bus applies the queue. Refusals cross as fixed codes.

## Network

The app contacts the network only for:

- the Home status check (`checkupdates`, `paru -Qua`),
- the Home news: the Garuda forum announcements feed and the Arch news
  feed (`toolbox_news::Source`), at most every 6 hours,
- the AUR metadata dump, only while the AUR setting is on,
- a PrivateBin upload after its confirm dialog,
- `rate-mirrors` when the user ranks the mirrors (the mirrors action of
  the GUI and the `mirrors` command). It runs as the user and times the
  mirrors of its `chaotic-aur` list. A dry run never ranks,
- the public address after **Show public address**,
- links the user opens, `ping` and `traceroute` to a host the user typed,
- NetworkManager's own connectivity check.

No telemetry, no update check of the app. A dry run sends nothing to
PrivateBin and asks no address service. A self-test build's dry run
reaches none of the servers.

Every HTTPS request goes through `toolbox_https::Https` (`crates/https`):
rustls with system certificates, HTTPS only, no redirects, a timeout and
a body cap per caller. Each agent is pinned to one host in its `Rules`
and port 443 and refuses a URL of another (`RequestError::OtherHost`)
before connecting. Any status but 2xx is
`RequestError::Status`, a redirect and `304` too. Only
`Https::conditional_get` reads a `304`, as `Conditional::NotModified`.
It keeps an `ETag` or `Last-Modified` of at most 256 bytes of visible
ASCII and sends it back only while a copy exists. Addresses are
constants, never built from input or an answer.

Proxies come from the environment, as ureq 3 reads them by default:
the first of `ALL_PROXY`, `all_proxy`, `HTTPS_PROXY`, `https_proxy`,
`HTTP_PROXY`, `http_proxy` that parses, minus the hosts in `NO_PROXY` or
`no_proxy`. An `http://` or `https://` proxy only sees a `CONNECT` to the
host. TLS still runs end to end and the certificate is checked against
the host, so a proxy cannot read or change an answer. A `socks` proxy is
not built in (no `socks-proxy` feature): ureq logs a warning and
connects directly. A `User-Agent` says `garuda-toolbox/<version>`, nothing of the
user. The news and the AUR dump store each attempt, failed or not, and
wait the full interval after it instead of retrying. Both keep their
copy and the attempt's meta file under the rules of `toolbox-cache`
(`toolbox_cache::Throttled`), each file mode 600.

- News: a post's link is kept only when it is a `WebUrl` in ASCII that
  starts with its source's post prefix.
- Public address (`toolbox_state::network::ADDRESS_SERVICE`): only the
  `<Ip>` element is read, and only when it parses as an IP address.
  Nothing is stored or logged.

### AUR metadata

One GET of `toolbox_aur::DUMP_URL`, the only AUR address. No RPC call.

- At most one attempt per 24 hours. The attempt time is stored before the
  request, so a crash waits a day too. An attempt whose time cannot be
  stored is not made. A stored time in the future counts as now.
- Conditional with the stored `ETag` and `Last-Modified`. One download at
  a time.
- At most 64 MiB gzipped, 256 MiB unpacked and 400 000 packages, each
  name once while reading. Only the kept fields are
  read, each cut to a fixed length. A name that is no `PackageName` drops
  its entry.
- No download while the AUR setting is off, also for an AUR change a
  command queued.
- The copy is replaced whole with mode 600. A failed download keeps the
  older one, which the page then marks as possibly out of date. A copy
  this version cannot read is removed and downloaded again at once.

### PrivateBin upload

One POST to `toolbox_privatebin::SERVER`, only after **Upload** in a
dialog that shows the exact text.

- `Sharer` takes a `Redacted`, which only `redact` makes. The dialog's
  `Question::Upload` holds it, and the answer hands back that very text,
  so a report that comes in meanwhile changes nothing. `Question::Delete`
  holds its paste the same way. No start from outside collects a report
  while an upload question is open. `Debug` of a `Redacted` prints its
  length.
- `redact` replaces:
  - the user name as written and the host name in any case, as words. An
    underscore belongs to the word, its dashes may all be `\x2d`,
  - the home folder up to the end of a word, the DMI serials anywhere,
  - UUIDs, also with `\x2d`, and 32 hexadecimal digits (a machine ID, but
    also an MD5 sum or an invocation ID),
  - MAC addresses with colons, dashes or underscores, or as the 12 digits
    behind `enx`, `wlx`, `wwx` and `ibx`. Not a date as
    `2026-11-08-12-05-07-00`. The 14 pairs of a firewall's line
    (`MAC=<target>:<sender>:08:00`) are two of them, a longer run of
    pairs is one,
  - public IPv4 and IPv6 addresses, also both ends of a range. Four
    numbers with dots are one, a version too.
- UUIDs, MACs and addresses may stand beside an underscore. One value keeps
  one number in all its forms.
- It leaves an IPv4 address with a word joined in front by `.` or `-`
  (`client-8.8.4.4`) or behind by `.` or `-` (`8.8.4.4.ovpn`,
  `3.3.41.1-1`), so also the reverse zone (`4.4.8.8.in-addr.arpa`).
- It leaves the user name in another case, the user and the host name beside
  an underscore, a letter or a digit, the user name behind an escape a
  program printed (`\nada`), a home folder in percent encoding, the serials
  of disks, disk IDs that are no UUID (`wwn-`, `nvme-eui` with 16 digits, a
  FAT volume ID), longer hex runs such as a SHA-256 sum, and private
  addresses.
- `diagnostics --upload` prints the report as it is, so its output is not
  fit to post, and uploads the redacted one.
- Encrypted with a random paste key, which stays in the link's fragment
  and never reaches the server.
- Only `status`, `id`, `deletetoken` and `message` of the answer are read.
  Links are built from the constant and an alphanumeric `id`.
- The delete link deletes on opening. Neither link is logged, `Debug`
  hides both. While `xdg-open` runs, the link it opens stands in the
  process list with its key, which other users of the computer can read.
