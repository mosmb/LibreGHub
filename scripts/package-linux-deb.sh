#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: package-linux-deb.sh <bin-dir> <arch> <out-dir> [version]

Build a Debian .deb package using portable ar + tar (works on macOS and Linux without dpkg-deb).
Accepted arch values: amd64, x86_64, arm64, aarch64.
EOF
}

fail() {
  printf 'ERROR: %s\n' "$1" >&2
  exit 1
}

if [[ $# -lt 3 || $# -gt 4 ]]; then
  usage >&2
  exit 1
fi

BIN_DIR="$1"
RAW_ARCH="$2"
OUT_DIR="$3"
VERSION="${4:-}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

case "$RAW_ARCH" in
  amd64|x86_64)
    DEB_ARCH="amd64"
    BIN_SUFFIX="x86_64"
    ;;
  arm64|aarch64)
    DEB_ARCH="arm64"
    BIN_SUFFIX="aarch64"
    ;;
  *)
    fail "Unsupported architecture '${RAW_ARCH}' (expected amd64, x86_64, arm64, or aarch64)"
    ;;
esac

if [[ -z "$VERSION" ]]; then
  VERSION="$(python3 - "${REPO_ROOT}/Cargo.toml" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
if not m:
    sys.exit("Unable to read workspace version from Cargo.toml")
print(m.group(1))
PY
)"
fi

VERSION="${VERSION#v}"
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$ ]]; then
  fail "Invalid version: ${VERSION}"
fi

[[ -d "$BIN_DIR" ]] || fail "Binary directory not found: ${BIN_DIR}"
DESKTOP_SRC="${REPO_ROOT}/packaging/linux/libreghub.desktop"
UDEV_SRC="${REPO_ROOT}/packaging/linux/99-libreghub.rules"
[[ -f "$DESKTOP_SRC" ]] || fail "Missing desktop entry: ${DESKTOP_SRC}"
[[ -f "$UDEV_SRC" ]] || fail "Missing udev rules: ${UDEV_SRC}"

command -v ar >/dev/null 2>&1 || fail "ar is required to assemble .deb archives"
command -v tar >/dev/null 2>&1 || fail "tar is required to assemble .deb archives"

resolve_binary() {
  local base="$1"
  if [[ -f "${BIN_DIR}/${base}" ]]; then
    printf '%s' "${BIN_DIR}/${base}"
    return 0
  fi
  if [[ -f "${BIN_DIR}/${base}-linux-${BIN_SUFFIX}" ]]; then
    printf '%s' "${BIN_DIR}/${base}-linux-${BIN_SUFFIX}"
    return 0
  fi
  fail "Missing binary '${base}' (or '${base}-linux-${BIN_SUFFIX}') in ${BIN_DIR}"
}

BIN_GUI="$(resolve_binary "libreghub")"
BIN_CLI="$(resolve_binary "libreghub-cli")"
BIN_PROBE="$(resolve_binary "libreghub-probe")"

WORK_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

DATA_DIR="${WORK_DIR}/data"
CTRL_DIR="${WORK_DIR}/control"
AR_DIR="${WORK_DIR}/ar"
mkdir -p "${DATA_DIR}/usr/bin" "${DATA_DIR}/usr/share/applications" "${DATA_DIR}/lib/udev/rules.d" "$CTRL_DIR" "$AR_DIR"

install -m 0755 "$BIN_GUI" "${DATA_DIR}/usr/bin/libreghub"
install -m 0755 "$BIN_CLI" "${DATA_DIR}/usr/bin/libreghub-cli"
install -m 0755 "$BIN_PROBE" "${DATA_DIR}/usr/bin/libreghub-probe"
install -m 0644 "$DESKTOP_SRC" "${DATA_DIR}/usr/share/applications/libreghub.desktop"
install -m 0644 "$UDEV_SRC" "${DATA_DIR}/lib/udev/rules.d/99-libreghub.rules"

INSTALLED_SIZE="$(du -sk "$DATA_DIR" | awk '{print $1}')"

cat >"${CTRL_DIR}/control" <<EOF
Package: libreghub
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_SIZE}
Maintainer: mosmb <78741436+mosmb@users.noreply.github.com>
Homepage: https://github.com/mosmb/LibreGHub
Description: Native Rust open-source replacement for Logitech G HUB
 Configures Logitech G mice, keyboards, and headsets directly over USB HID++ 2.0
 with onboard memory profiles, DPI/polling controls, button remapping, macros,
 LIGHTSYNC and per-key RGB, headset EQ, and battery monitoring.
 Local-first with zero telemetry and no firmware flashing.
EOF
chmod 0644 "${CTRL_DIR}/control"

cat >"${CTRL_DIR}/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload-rules || true
  udevadm trigger || true
fi
exit 0
EOF
chmod 0755 "${CTRL_DIR}/postinst"

cat >"${CTRL_DIR}/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload-rules || true
fi
exit 0
EOF
chmod 0755 "${CTRL_DIR}/postrm"

create_tar_gz() {
  local src_dir="$1"
  local out_file="$2"
  shift 2
  if tar --version 2>/dev/null | grep -qi "GNU tar"; then
    tar -C "$src_dir" --owner=0 --group=0 --numeric-owner -czf "$out_file" "$@"
  else
    COPYFILE_DISABLE=1 tar -C "$src_dir" --format ustar --no-xattrs --no-mac-metadata --uid 0 --gid 0 --uname root --gname root -czf "$out_file" "$@"
  fi
}

printf '2.0\n' >"${AR_DIR}/debian-binary"
create_tar_gz "$CTRL_DIR" "${AR_DIR}/control.tar.gz" ./control ./postinst ./postrm
create_tar_gz "$DATA_DIR" "${AR_DIR}/data.tar.gz" ./usr ./lib

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
DEB_PATH="${OUT_DIR}/libreghub_${VERSION}_${DEB_ARCH}.deb"
rm -f "$DEB_PATH"

(
  cd "$AR_DIR"
  ar -rcS "$DEB_PATH" debian-binary control.tar.gz data.tar.gz
)

printf 'Created %s\n' "$DEB_PATH"
