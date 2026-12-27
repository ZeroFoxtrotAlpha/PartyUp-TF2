#!/bin/bash
# Makes the folder the Manager for Linux is built in: a small Ubuntu 20.04, so the program runs on
# everything that's newer than that. Only needed once.
#
#   sudo tools/linux/prepare.sh [folder]
#
# Needs debootstrap.
set -euo pipefail
root=${1:-/opt/partyup-build/focal}
[ "$(id -u)" = 0 ] || { echo "This has to run as root."; exit 1; }
if [ ! -e "$root/ready" ]; then
  mkdir -p "$root"
  debootstrap --variant=minbase --components=main,universe focal "$root" http://archive.ubuntu.com/ubuntu
  cat > "$root/etc/apt/sources.list" << 'EOF'
deb [arch=amd64] http://archive.ubuntu.com/ubuntu focal main universe
deb [arch=amd64] http://archive.ubuntu.com/ubuntu focal-updates main universe
EOF
  chroot "$root" apt-get -q update
  DEBIAN_FRONTEND=noninteractive chroot "$root" apt-get -q -y --no-install-recommends install \
    gcc libc6-dev pkg-config libudev-dev libwayland-dev ca-certificates
  touch "$root/ready"
fi
echo "Ready: $root"
