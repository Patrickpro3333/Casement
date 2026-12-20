#!/bin/bash
# Runs install.sh --yes in clean containers (rootless podman) as a normal user with sudo, then checks the result.
#   bash tests/install-in-containers.sh [ubuntu] [lxqt] [lubuntu] [fedora] [arch]     (default: all five)
# lxqt: Ubuntu with LXQt (like Lubuntu), installed with --lxqt, then a real LXQt session photographed (/tmp/casement-test-out)
# Downloads each system's image and the packages the installer installs; podman keeps them until
# "podman rmi" / "podman system prune -a". Logs: /tmp/casement-install-<system>.log
set -uo pipefail
R=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)
declare -A IMAGE=([ubuntu]=docker.io/library/ubuntu:24.04 [lxqt]=docker.io/library/ubuntu:24.04 [lubuntu]=docker.io/library/ubuntu:24.04 [fedora]=registry.fedoraproject.org/fedora:latest
                  [arch]=docker.io/library/archlinux:latest)
declare -A PREP=(
  [ubuntu]="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq sudo ca-certificates xvfb xauth x11-utils ffmpeg >/dev/null"
  [lxqt]="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq sudo ca-certificates xvfb xauth dbus-x11 lxqt-core openbox qterminal x11-utils ffmpeg >/dev/null"
  [lubuntu]="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq sudo ca-certificates xvfb xauth dbus-x11 lxqt-core lubuntu-default-settings lubuntu-artwork openbox qterminal x11-utils ffmpeg >/dev/null"
  [fedora]="dnf install -y -q sudo xorg-x11-server-Xvfb xorg-x11-xauth dbus-daemon dbus-tools xwininfo ffmpeg-free >/dev/null"
  [arch]="pacman-key --init >/dev/null && pacman-key --populate >/dev/null && pacman -Syu --noconfirm --needed sudo xorg-server-xvfb xorg-xauth xorg-xwininfo ffmpeg >/dev/null")

for sys in "${@:-ubuntu lxqt lubuntu fedora arch}"; do
  for s in $sys; do
    log=/tmp/casement-install-$s.log
    echo "== $s (${IMAGE[$s]}), log: $log"
    mkdir -p /tmp/casement-test-out
    podman run --rm -v "$R:/src:ro,Z" -v /tmp/casement-test-out:/out:Z "${IMAGE[$s]}" \
        bash /src/tests/container/inside.sh "${PREP[$s]}" "$([[ $s == lxqt || $s == lubuntu ]] && echo --lxqt)" "$s" > "$log" 2>&1
    grep -E '^  |installer exit|^== ' "$log" | grep -v '^  *$'
  done
done
