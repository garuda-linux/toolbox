#!/usr/bin/env bash
#   scripts/selftest.sh [suite]
# SELFTEST_BINARY names a garuda-toolbox built with the selftest feature,
# which is run instead of building one, as scripts/lima-profile.sh and
# scripts/garuda-selftest.sh do.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
suite=${1:-all}
case $suite in
. | .. | */*)
  echo "bad suite name '$suite': one name, not a path" >&2
  exit 2
  ;;
esac

command -v weston >/dev/null || {
  echo "weston is missing: run inside the dev shell" >&2
  exit 2
}

binary=${SELFTEST_BINARY:-}
if [ -z "$binary" ]; then
  cargo build --quiet --manifest-path "$repo/Cargo.toml" \
    -p toolbox-helper -p toolbox-gui --features toolbox-gui/selftest
  binary="${CARGO_TARGET_DIR:-$repo/target}/debug/garuda-toolbox"
fi

if [ -n "${SELFTEST_ROOT:-}" ]; then
  dir="$SELFTEST_ROOT/$suite"
  rm -rf "$dir"
else
  # A fixed name in a shared /tmp lets another user plant the directory.
  dir=$(mktemp -d -t "garuda-toolbox-selftest-$suite.XXXXXX")
fi
mkdir -p "$dir/shots" "$dir/config" "$dir/cache" "$dir/state" "$dir/data"
mkdir -m 700 "$dir/runtime"

export XDG_CONFIG_HOME="$dir/config" XDG_CACHE_HOME="$dir/cache" XDG_STATE_HOME="$dir/state"

# eframe keeps the window state there, which must not touch the real one.
export XDG_DATA_HOME="$dir/data"
export XDG_RUNTIME_DIR="$dir/runtime" XDG_CURRENT_DESKTOP=
export GARUDA_TOOLBOX_HELPER=dry-run
export GARUDA_TOOLBOX_SELFTEST_DIR="$dir/shots" GARUDA_TOOLBOX_SELFTEST_SUITE="$suite"
# Mesa's FIFO presents under headless weston wait about 13 s a frame on CI.
export MESA_VK_WSI_PRESENT_MODE=immediate

# Made here, not in git, because many users' ignore files leave these out.
configs="$dir/configs"
cp -r "$repo/tests/selftest/configs" "$configs"
chmod -R u+w "$configs"
mkdir -p "$configs/root/run/systemd/resolve" "$configs/home"
printf '%s\n' '# ~/.bashrc' "alias ll='ls -l'" >"$configs/home/.bashrc"
printf 'nameserver 127.0.0.53\n' >"$configs/root/run/systemd/resolve/stub-resolv.conf"
# Defaults for the reset tab: Micro's settings are new to the home,
# Starship's equal them already.
skel="$configs/root/etc/skel/.config"
mkdir -p "$skel/micro" "$configs/home/.config"
printf '{}\n' >"$skel/micro/settings.json"
printf 'add_newline = false\n' >"$skel/starship.toml"
cp -p "$skel/starship.toml" "$configs/home/.config/starship.toml"
ln -s ../run/systemd/resolve/stub-resolv.conf "$configs/root/etc/resolv.conf"
printf 'root ALL=(ALL:ALL) ALL\n\0' >"$configs/root/etc/sudoers"
# Copies for Home's merge dialog: the Lima pacman.conf as its own .pacnew
# beside it with Color commented out, and a .pacsave whose file is gone.
# shellcheck source=scripts/selftest-fixtures.sh
source "$repo/scripts/selftest-fixtures.sh"
pacman_conf="$repo/$pacman_conf_fixture"
cp "$pacman_conf" "$configs/root/etc/pacman.conf.pacnew"
sed 's/^Color$/#Color/' "$pacman_conf" >"$configs/root/etc/pacman.conf"
cp "$repo/$locale_gen_fixture" "$configs/root/etc/locale.gen.pacsave"
export GARUDA_TOOLBOX_SELFTEST_CONFIGS="$configs"

mkdir -p "$XDG_CONFIG_HOME/garuda-toolbox"
printf '[packages]\nshow_aur = true\n' >"$XDG_CONFIG_HOME/garuda-toolbox/settings.toml"

# Larger than the window's default size (app/gui/src/start.rs).
screen_width=1632
screen_height=1104
# The runners render on the CPU, where a full run takes about an hour.
run_timeout=7200

weston --backend=headless --width="$screen_width" --height="$screen_height" \
  --socket=selftest --idle-time=0 >"$dir/weston.log" 2>&1 &
weston_pid=$!
trap 'kill "$weston_pid" 2>/dev/null || true' EXIT

for _ in $(seq 100); do
  [ -S "$XDG_RUNTIME_DIR/selftest" ] && break
  sleep 0.1
done
[ -S "$XDG_RUNTIME_DIR/selftest" ] || {
  echo "weston did not start, see $dir/weston.log" >&2
  exit 2
}

# Boot Repair only shows on the live ISO, its suite runs it in test mode.
flags=()
case $suite in
bootrepair | all) flags+=(--boot-repair) ;;
esac

started=$(date +%s)
status=0
vulkan=()

[ -z "${TOOLBOX_TEST_VULKAN:-}" ] || vulkan=("VK_DRIVER_FILES=$TOOLBOX_TEST_VULKAN")

# A session bus of its own, which the global menu suite clicks through. Its
# configuration is written here, as a container with only Nix has none in /etc.
cat >"$dir/session-bus.conf" <<'EOF'
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <auth>EXTERNAL</auth>
  <standard_session_servicedirs/>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF

env -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY=selftest "${vulkan[@]}" \
  timeout "$run_timeout" dbus-run-session --config-file="$dir/session-bus.conf" -- "$binary" "${flags[@]}" >"$dir/out.log" 2>&1 || status=$?

verdict=$(cat "$dir/shots/result" 2>/dev/null || echo "FAIL: no verdict (exit $status), see $dir/out.log")
# Read by scripts/selftest-junit.sh.
code=$status
[ "$verdict" = PASS ] || [ "$code" != 0 ] || code=1
echo "$code $(($(date +%s) - started))" >"$dir/result"
echo "SELFTEST $verdict"
echo "shots: $dir/shots"
[ "$verdict" = PASS ]
