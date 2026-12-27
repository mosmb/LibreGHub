#!/usr/bin/env bash
set -euo pipefail

APP_ONLY=0
POSITIONAL=()

usage() {
  cat <<'EOF'
Usage: package-macos-app.sh [--app-only] <bin-dir> <out-dir> [version]

Assemble LibreGHub.app and (on macOS unless --app-only is passed) build a .dmg image.
EOF
}

fail() {
  printf 'ERROR: %s\n' "$1" >&2
  exit 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --app-only)
      APP_ONLY=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      POSITIONAL+=("$1")
      shift
      ;;
  esac
done

if [[ ${#POSITIONAL[@]} -lt 2 || ${#POSITIONAL[@]} -gt 3 ]]; then
  usage >&2
  exit 1
fi

BIN_DIR="${POSITIONAL[0]}"
OUT_DIR="${POSITIONAL[1]}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${POSITIONAL[2]:-}"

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
PLIST_TEMPLATE="${REPO_ROOT}/packaging/macos/Info.plist"
[[ -f "$PLIST_TEMPLATE" ]] || fail "Missing Info.plist template: ${PLIST_TEMPLATE}"

resolve_binary() {
  local base="$1"
  if [[ -f "${BIN_DIR}/${base}" ]]; then
    printf '%s' "${BIN_DIR}/${base}"
    return 0
  fi
  for candidate in "${BIN_DIR}/${base}-macos-arm64" "${BIN_DIR}/${base}-macos-x86_64"; do
    if [[ -f "$candidate" ]]; then
      printf '%s' "$candidate"
      return 0
    fi
  done
  fail "Missing binary '${base}' in ${BIN_DIR}"
}

detect_dmg_arch() {
  local raw
  raw="$(uname -m)"
  case "$raw" in
    arm64|aarch64) printf 'arm64' ;;
    x86_64|amd64) printf 'x86_64' ;;
    *) printf '%s' "$raw" ;;
  esac
}

BIN_GUI="$(resolve_binary "libreghub")"
BIN_CLI="$(resolve_binary "libreghub-cli")"
BIN_PROBE="$(resolve_binary "libreghub-probe")"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
[[ "$OUT_DIR" != "/" ]] || fail "Refusing to write into /"

APP_DIR="${OUT_DIR}/LibreGHub.app"
rm -rf "$APP_DIR"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

install -m 0755 "$BIN_GUI" "${APP_DIR}/Contents/MacOS/libreghub"
install -m 0755 "$BIN_CLI" "${APP_DIR}/Contents/MacOS/libreghub-cli"
install -m 0755 "$BIN_PROBE" "${APP_DIR}/Contents/MacOS/libreghub-probe"
printf 'APPL????' >"${APP_DIR}/Contents/PkgInfo"

python3 - "$PLIST_TEMPLATE" "${APP_DIR}/Contents/Info.plist" "$VERSION" <<'PY'
import plistlib, sys
src, dst, version = sys.argv[1], sys.argv[2], sys.argv[3]
with open(src, "rb") as f:
    data = plistlib.load(f)
data["CFBundleShortVersionString"] = version
data["CFBundleVersion"] = version
with open(dst, "wb") as f:
    plistlib.dump(data, f, fmt=plistlib.FMT_XML, sort_keys=False)
PY
chmod 0644 "${APP_DIR}/Contents/Info.plist"

if command -v plutil >/dev/null 2>&1; then
  plutil -lint "${APP_DIR}/Contents/Info.plist"
fi

printf 'Staged %s (version %s)\n' "$APP_DIR" "$VERSION"

if [[ "$APP_ONLY" -eq 1 ]]; then
  exit 0
fi

if [[ "$(uname -s)" != "Darwin" ]] || ! command -v hdiutil >/dev/null 2>&1; then
  printf 'Skipping DMG creation (requires macOS hdiutil); app bundle is ready at %s\n' "$APP_DIR"
  exit 0
fi

ARCH="$(detect_dmg_arch)"
DMG_NAME="LibreGHub-${VERSION}-macos-${ARCH}.dmg"
DMG_PATH="${OUT_DIR}/${DMG_NAME}"
DMG_STAGE="$(mktemp -d)"
cleanup() {
  rm -rf "$DMG_STAGE"
}
trap cleanup EXIT

cp -R "$APP_DIR" "${DMG_STAGE}/LibreGHub.app"
ln -s /Applications "${DMG_STAGE}/Applications"
rm -f "$DMG_PATH"

hdiutil create -volname "LibreGHub ${VERSION}" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
printf 'Created %s\n' "$DMG_PATH"
