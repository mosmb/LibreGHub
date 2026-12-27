#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: package-linux-appdir.sh <bin-dir> <out-dir> [version]

Stage a LibreGHub.AppDir directory ready for appimagetool.
EOF
}

fail() {
  printf 'ERROR: %s\n' "$1" >&2
  exit 1
}

if [[ $# -lt 2 || $# -gt 3 ]]; then
  usage >&2
  exit 1
fi

BIN_DIR="$1"
OUT_DIR="$2"
VERSION="${3:-}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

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

resolve_binary() {
  local base="$1"
  if [[ -f "${BIN_DIR}/${base}" ]]; then
    printf '%s' "${BIN_DIR}/${base}"
    return 0
  fi
  for candidate in "${BIN_DIR}/${base}-linux-x86_64" "${BIN_DIR}/${base}-linux-aarch64"; do
    if [[ -f "$candidate" ]]; then
      printf '%s' "$candidate"
      return 0
    fi
  done
  fail "Missing binary '${base}' in ${BIN_DIR}"
}

BIN_GUI="$(resolve_binary "libreghub")"
BIN_CLI="$(resolve_binary "libreghub-cli")"
BIN_PROBE="$(resolve_binary "libreghub-probe")"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
[[ "$OUT_DIR" != "/" ]] || fail "Refusing to write into /"

APPDIR="${OUT_DIR}/LibreGHub.AppDir"
rm -rf "$APPDIR"
mkdir -p "${APPDIR}/usr/bin" "${APPDIR}/usr/share/applications" "${APPDIR}/lib/udev/rules.d"

install -m 0755 "$BIN_GUI" "${APPDIR}/usr/bin/libreghub"
install -m 0755 "$BIN_CLI" "${APPDIR}/usr/bin/libreghub-cli"
install -m 0755 "$BIN_PROBE" "${APPDIR}/usr/bin/libreghub-probe"
install -m 0644 "$DESKTOP_SRC" "${APPDIR}/libreghub.desktop"
install -m 0644 "$DESKTOP_SRC" "${APPDIR}/usr/share/applications/libreghub.desktop"
install -m 0644 "$UDEV_SRC" "${APPDIR}/99-libreghub.rules"
install -m 0644 "$UDEV_SRC" "${APPDIR}/lib/udev/rules.d/99-libreghub.rules"

cat >"${APPDIR}/AppRun" <<'EOF'
#!/bin/sh
set -eu
HERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
exec "${HERE}/usr/bin/libreghub" "$@"
EOF
chmod 0755 "${APPDIR}/AppRun"

printf 'Staged %s (version %s)\n' "$APPDIR" "$VERSION"
