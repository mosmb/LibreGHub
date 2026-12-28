#!/usr/bin/env bash
set -euo pipefail

VERSION="v0.6.1"
LOCAL_DIR=""
PREFIX=""
WITH_SYSTEMD=0
SKIP_UDEV=0
UNINSTALL=0

usage() {
  cat <<'EOF'
Usage: install.sh [OPTIONS]

Install or uninstall LibreGHub on Linux.

Options:
  --version <tag>    Release tag to download (default: v0.6.1)
  --local-dir <dir>  Install offline from a local directory containing binaries
  --prefix <dir>     Install prefix (default: ~/.local for user, /usr/local for root)
  --with-systemd     Install the systemd user daemon unit after installing
  --skip-udev        Skip installing 99-libreghub.rules
  --uninstall        Remove installed LibreGHub binaries, desktop entry, and rules
  -h, --help         Show this help message
EOF
}

fail() {
  printf 'ERROR: %s\n' "$1" >&2
  exit 1
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)
      [[ $# -ge 2 ]] || fail "--version requires a value"
      VERSION="$2"
      shift 2
      ;;
    --local-dir)
      [[ $# -ge 2 ]] || fail "--local-dir requires a directory path"
      LOCAL_DIR="$2"
      shift 2
      ;;
    --prefix)
      [[ $# -ge 2 ]] || fail "--prefix requires a directory path"
      PREFIX="$2"
      shift 2
      ;;
    --with-systemd)
      WITH_SYSTEMD=1
      shift
      ;;
    --skip-udev)
      SKIP_UDEV=1
      shift
      ;;
    --uninstall)
      UNINSTALL=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      fail "Unknown argument: $1"
      ;;
  esac
done

if [[ -z "$PREFIX" ]]; then
  if [[ "$(id -u)" -eq 0 ]]; then
    PREFIX="/usr/local"
  else
    PREFIX="${HOME}/.local"
  fi
fi

if [[ "$(id -u)" -eq 0 ]]; then
  DESKTOP_DIR="/usr/share/applications"
else
  DESKTOP_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"
fi

BIN_DIR="${PREFIX}/bin"
DESKTOP_PATH="${DESKTOP_DIR}/libreghub.desktop"
UDEV_PATH="/etc/udev/rules.d/99-libreghub.rules"
SYSTEMD_PATH="${XDG_CONFIG_HOME:-${HOME}/.config}/systemd/user/libreghub.service"
BINARIES=("libreghub" "libreghub-cli" "libreghub-probe")

detect_arch() {
  local raw
  raw="$(uname -m)"
  case "$raw" in
    x86_64|amd64) printf 'x86_64' ;;
    aarch64|arm64) printf 'aarch64' ;;
    *) fail "Unsupported Linux architecture: ${raw}" ;;
  esac
}

sha256_file() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print tolower($1)}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print tolower($1)}'
  else
    fail "Neither sha256sum nor shasum is available to verify checksums"
  fi
}

lookup_checksum() {
  local sums_file="$1"
  local lookup_name="$2"
  awk -v name="$lookup_name" '
    /^[[:space:]]*#/ || NF < 2 { next }
    {
      f = $2
      sub(/^\*/, "", f)
      n = split(f, parts, "/")
      if (parts[n] == name) { print tolower($1); exit }
    }
  ' "$sums_file"
}

verify_checksum() {
  local file="$1"
  local sums_file="$2"
  local lookup_name="$3"
  local expected actual

  expected="$(lookup_checksum "$sums_file" "$lookup_name")"
  [[ -n "$expected" ]] || fail "Checksum entry for ${lookup_name} missing from ${sums_file}"
  actual="$(sha256_file "$file")"
  if [[ "$actual" != "$expected" ]]; then
    fail "SHA-256 mismatch for ${lookup_name}: expected ${expected}, got ${actual}"
  fi
}

reload_udev() {
  if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules && udevadm trigger
  fi
}

if [[ "$UNINSTALL" -eq 1 ]]; then
  for bin in "${BINARIES[@]}"; do
    rm -f "${BIN_DIR}/${bin}"
  done
  rm -f "$DESKTOP_PATH"
  rm -f "$SYSTEMD_PATH"
  rm -f "${PREFIX}/share/libreghub/99-libreghub.rules"
  rmdir "${PREFIX}/share/libreghub" 2>/dev/null || true
  if [[ "$(id -u)" -eq 0 && -f "$UDEV_PATH" ]]; then
    rm -f "$UDEV_PATH"
    reload_udev
  elif [[ -f "$UDEV_PATH" ]]; then
    printf 'Note: run as root to remove %s\n' "$UDEV_PATH"
  fi
  printf 'Uninstalled LibreGHub from %s\n' "$PREFIX"
  exit 0
fi

if [[ "$VERSION" != v* ]]; then
  VERSION="v${VERSION}"
fi

if [[ ! "$VERSION" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$ ]]; then
  fail "Invalid version tag: ${VERSION}"
fi

ARCH="$(detect_arch)"
SCRIPT_DIR=""
if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi
STAGING_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$STAGING_DIR"
}
trap cleanup EXIT

declare -a STAGED_NAMES=()
SUMS_FILE=""

if [[ -n "$LOCAL_DIR" ]]; then
  [[ -d "$LOCAL_DIR" ]] || fail "Local directory not found: ${LOCAL_DIR}"
  if [[ -f "${LOCAL_DIR}/SHA256SUMS.txt" ]]; then
    SUMS_FILE="${LOCAL_DIR}/SHA256SUMS.txt"
  fi
  for bin in "${BINARIES[@]}"; do
    src_name=""
    if [[ -f "${LOCAL_DIR}/${bin}" ]]; then
      src_name="$bin"
    elif [[ -f "${LOCAL_DIR}/${bin}-linux-${ARCH}" ]]; then
      src_name="${bin}-linux-${ARCH}"
    else
      fail "Missing binary in ${LOCAL_DIR}: expected ${bin} or ${bin}-linux-${ARCH}"
    fi
    cp "${LOCAL_DIR}/${src_name}" "${STAGING_DIR}/${bin}"
    STAGED_NAMES+=("${bin}:${src_name}")
  done
  if [[ -f "${LOCAL_DIR}/99-libreghub.rules" ]]; then
    cp "${LOCAL_DIR}/99-libreghub.rules" "${STAGING_DIR}/99-libreghub.rules"
    if [[ -n "$SUMS_FILE" && -n "$(lookup_checksum "$SUMS_FILE" "99-libreghub.rules")" ]]; then
      STAGED_NAMES+=("99-libreghub.rules:99-libreghub.rules")
    fi
  elif [[ -n "$SCRIPT_DIR" && -f "${SCRIPT_DIR}/99-libreghub.rules" ]]; then
    cp "${SCRIPT_DIR}/99-libreghub.rules" "${STAGING_DIR}/99-libreghub.rules"
  fi
  if [[ -f "${LOCAL_DIR}/libreghub.desktop" ]]; then
    cp "${LOCAL_DIR}/libreghub.desktop" "${STAGING_DIR}/libreghub.desktop"
  elif [[ -n "$SCRIPT_DIR" && -f "${SCRIPT_DIR}/libreghub.desktop" ]]; then
    cp "${SCRIPT_DIR}/libreghub.desktop" "${STAGING_DIR}/libreghub.desktop"
  fi
else
  command -v curl >/dev/null 2>&1 || fail "curl is required for release downloads (or use --local-dir)"
  BASE_URL="https://github.com/mosmb/LibreGHub/releases/download/${VERSION}"
  SUMS_FILE="${STAGING_DIR}/SHA256SUMS.txt"
  curl --fail --silent --show-error --location "${BASE_URL}/SHA256SUMS.txt" -o "$SUMS_FILE"
  for bin in "${BINARIES[@]}"; do
    asset="${bin}-linux-${ARCH}"
    curl --fail --silent --show-error --location "${BASE_URL}/${asset}" -o "${STAGING_DIR}/${bin}"
    STAGED_NAMES+=("${bin}:${asset}")
  done
  curl --fail --silent --show-error --location "${BASE_URL}/99-libreghub.rules" -o "${STAGING_DIR}/99-libreghub.rules"
  STAGED_NAMES+=("99-libreghub.rules:99-libreghub.rules")
  if [[ -n "$SCRIPT_DIR" && -f "${SCRIPT_DIR}/libreghub.desktop" ]]; then
    cp "${SCRIPT_DIR}/libreghub.desktop" "${STAGING_DIR}/libreghub.desktop"
  else
    cat >"${STAGING_DIR}/libreghub.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=LibreGHub
GenericName=Logitech G Peripheral Configurator
Comment=Native Rust open-source alternative to Logitech G HUB over USB HID++ 2.0
Exec=libreghub
Icon=libreghub
Terminal=false
Categories=Settings;HardwareSettings;Utility;
Keywords=logitech;gaming;mouse;keyboard;headset;hid;rgb;dpi;
StartupNotify=false
StartupWMClass=libreghub
EOF
  fi
fi

if [[ -n "$SUMS_FILE" ]]; then
  for entry in "${STAGED_NAMES[@]}"; do
    local_bin="${entry%%:*}"
    lookup="${entry#*:}"
    verify_checksum "${STAGING_DIR}/${local_bin}" "$SUMS_FILE" "$lookup"
  done
  printf 'Verified SHA-256 checksums for all staged files.\n'
fi

mkdir -p "$BIN_DIR" "$DESKTOP_DIR"
for bin in "${BINARIES[@]}"; do
  install -m 0755 "${STAGING_DIR}/${bin}" "${BIN_DIR}/${bin}"
done

if [[ -f "${STAGING_DIR}/libreghub.desktop" ]]; then
  install -m 0644 "${STAGING_DIR}/libreghub.desktop" "$DESKTOP_PATH"
fi

if [[ "$SKIP_UDEV" -eq 0 && -f "${STAGING_DIR}/99-libreghub.rules" ]]; then
  if [[ "$(id -u)" -eq 0 ]]; then
    mkdir -p /etc/udev/rules.d
    install -m 0644 "${STAGING_DIR}/99-libreghub.rules" "$UDEV_PATH"
    reload_udev
    printf 'Installed udev rules to %s and reloaded udev.\n' "$UDEV_PATH"
  else
    PERSISTENT_RULES="${PREFIX}/share/libreghub/99-libreghub.rules"
    mkdir -p "${PREFIX}/share/libreghub"
    install -m 0644 "${STAGING_DIR}/99-libreghub.rules" "$PERSISTENT_RULES"
    printf 'Saved udev rules to %s. To enable non-root USB HID++ access, run:\n' "$PERSISTENT_RULES"
    printf '  sudo install -m 0644 %q %s && sudo udevadm control --reload-rules && sudo udevadm trigger\n' "$PERSISTENT_RULES" "$UDEV_PATH"
  fi
fi

if [[ "$WITH_SYSTEMD" -eq 1 ]]; then
  "${BIN_DIR}/libreghub" --install-systemd
fi

printf 'Installed LibreGHub (%s) to %s\n' "$VERSION" "$BIN_DIR"
