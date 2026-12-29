#!/usr/bin/env bash
set -euo pipefail

if [[ -d "${HOME}/.cargo/bin" ]]; then
  export PATH="${HOME}/.cargo/bin:${PATH}"
fi

start_ns="$(python3 -c 'import time; print(int(time.time() * 1000))')"

repo_root="$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/.." && pwd))"
cd "$repo_root"

fail() {
  printf 'FAIL: %s\n' "$1" >&2
  exit 1
}

echo "==> Checking required repository files"
required_files=(
  "LICENSE"
  "README.md"
  "CONTRIBUTING.md"
  "CODE_OF_CONDUCT.md"
  "SECURITY.md"
  "CHANGELOG.md"
  "AGENTS.md"
  ".gitignore"
  ".github/ISSUE_TEMPLATE/bug_report.yml"
  ".github/ISSUE_TEMPLATE/device_support.yml"
  ".github/ISSUE_TEMPLATE/feature_request.yml"
  ".github/ISSUE_TEMPLATE/config.yml"
  ".github/PULL_REQUEST_TEMPLATE.md"
  "packaging/winget/mosmb.LibreGHub.yaml"
  "packaging/winget/mosmb.LibreGHub.installer.yaml"
  "packaging/winget/mosmb.LibreGHub.locale.en-US.yaml"
  "packaging/scoop/libreghub.json"
  "packaging/windows/install.ps1"
  "packaging/macos/Info.plist"
  "packaging/homebrew/libreghub.rb"
  "packaging/linux/99-libreghub.rules"
  "packaging/linux/libreghub.desktop"
  "packaging/linux/install.sh"
  "scripts/package-macos-app.sh"
  "scripts/package-linux-deb.sh"
  "scripts/package-linux-appdir.sh"
  "scripts/bench.sh"
  "scripts/bench-windows.ps1"
  "scripts/pr-check.sh"
)

for file in "${required_files[@]}"; do
  if [[ ! -s "$file" ]]; then
    fail "Missing or empty required file: $file"
  fi
done
echo "OK: ${#required_files[@]} required files present and non-empty."

echo "==> Checking no GitHub Actions workflows exist"
if [[ -e ".github/workflows" || -L ".github/workflows" ]]; then
  fail ".github/workflows must not exist (no GitHub Actions policy)."
fi
echo "OK: .github/workflows is absent."

echo "==> Validating GitHub issue template YAML files"
python3 - <<'PY'
import pathlib
import re
import sys

template_dir = pathlib.Path(".github/ISSUE_TEMPLATE")
yaml_files = sorted(
    p for p in template_dir.iterdir()
    if p.is_file() and p.suffix.lower() in {".yml", ".yaml"}
)
if not yaml_files:
    sys.exit("FAIL: No YAML files found under .github/ISSUE_TEMPLATE")

try:
    import yaml  # type: ignore
    has_pyyaml = True
except ImportError:
    has_pyyaml = False


block_indicators = {"|", "|-", "|+", ">", ">-", ">+"}


def strip_inline_comment(text: str) -> str:
    in_single = False
    in_double = False
    i = 0
    while i < len(text):
        ch = text[i]
        if in_double:
            if ch == "\\":
                i += 2
                continue
            if ch == '"':
                in_double = False
        elif in_single:
            if ch == "'":
                if i + 1 < len(text) and text[i + 1] == "'":
                    i += 2
                    continue
                in_single = False
        else:
            if ch == '"':
                in_double = True
            elif ch == "'":
                in_single = True
            elif ch == "#" and (i == 0 or text[i - 1].isspace()):
                return text[:i].rstrip()
        i += 1
    return text.rstrip()


def parse_scalar(raw: str):
    val = strip_inline_comment(raw.strip())
    if not val:
        return ""
    if val in {"true", "True", "TRUE"}:
        return True
    if val in {"false", "False", "FALSE"}:
        return False
    if val in {"null", "Null", "NULL", "~"}:
        return None
    if val.startswith("[") and val.endswith("]"):
        inner = val[1:-1].strip()
        if not inner:
            return []
        return [parse_scalar(part) for part in inner.split(",")]
    if (val.startswith('"') and val.endswith('"')) or (val.startswith("'") and val.endswith("'")):
        if len(val) < 2:
            raise ValueError(f"Unbalanced quotes in scalar: {raw}")
        return val[1:-1]
    if val.startswith('"') or val.startswith("'"):
        raise ValueError(f"Unbalanced quotes in scalar: {raw}")
    if re.fullmatch(r"-?\d+", val):
        return int(val)
    return val


def split_key_value(text: str, line_no: int, path: pathlib.Path):
    in_single = False
    in_double = False
    for idx, ch in enumerate(text):
        if ch == "'" and not in_double:
            in_single = not in_single
        elif ch == '"' and not in_single:
            in_double = not in_double
        elif ch == ":" and not in_single and not in_double:
            if idx + 1 == len(text) or text[idx + 1] == " ":
                key = text[:idx].strip()
                if not key:
                    raise ValueError(f"{path}:{line_no}: empty mapping key")
                return key, text[idx + 1:].strip()
    raise ValueError(f"{path}:{line_no}: expected 'key: value' mapping entry, got: {text}")


def fallback_parse_yaml(path: pathlib.Path):
    raw_lines = path.read_text(encoding="utf-8").splitlines()
    tokens = []
    i = 0
    while i < len(raw_lines):
        line = raw_lines[i]
        line_no = i + 1
        if not line.strip() or line.lstrip().startswith("#"):
            i += 1
            continue
        leading = len(line) - len(line.lstrip(" \t"))
        if "\t" in line[:leading]:
            raise ValueError(f"{path}:{line_no}: tab character used for indentation")
        content = strip_inline_comment(line[leading:])
        candidate = content[2:].strip() if content.startswith("- ") else content
        is_block_header = False
        try:
            _, candidate_val = split_key_value(candidate, line_no, path)
            is_block_header = candidate_val in block_indicators
        except ValueError:
            pass
        if is_block_header:
            # Consume block scalar lines indented deeper than current line.
            tokens.append((leading, line_no, content))
            block_lines = []
            j = i + 1
            while j < len(raw_lines):
                nxt = raw_lines[j]
                if not nxt.strip():
                    block_lines.append("")
                    j += 1
                    continue
                nxt_indent = len(nxt) - len(nxt.lstrip(" \t"))
                if "\t" in nxt[:nxt_indent]:
                    raise ValueError(f"{path}:{j + 1}: tab character used for indentation")
                if nxt_indent <= leading:
                    break
                block_lines.append(nxt[nxt_indent:])
                j += 1
            tokens.append((leading + 2, line_no + 1, "__BLOCK__:" + "\n".join(block_lines)))
            i = j
            continue
        tokens.append((leading, line_no, content))
        i += 1

    idx = 0

    def parse_node(expected_indent: int):
        nonlocal idx
        if idx >= len(tokens):
            return None
        indent, _, text = tokens[idx]
        if indent < expected_indent:
            return None
        if text == "-" or text.startswith("- "):
            return parse_seq(indent)
        return parse_map(indent)

    def parse_seq(seq_indent: int):
        nonlocal idx
        items = []
        while idx < len(tokens):
            indent, line_no, text = tokens[idx]
            if indent < seq_indent:
                break
            if indent > seq_indent:
                raise ValueError(f"{path}:{line_no}: unexpected indentation inside sequence")
            if not (text == "-" or text.startswith("- ")):
                break
            rest = text[1:].strip() if len(text) > 1 else ""
            idx += 1
            if not rest:
                if idx < len(tokens) and tokens[idx][0] > seq_indent:
                    items.append(parse_node(tokens[idx][0]))
                else:
                    items.append(None)
                continue
            try:
                key, val_raw = split_key_value(rest, line_no, path)
                item_map = {}
                if val_raw in block_indicators:
                    if idx < len(tokens) and tokens[idx][2].startswith("__BLOCK__:"):
                        item_map[key] = tokens[idx][2][len("__BLOCK__:"):]
                        idx += 1
                    else:
                        item_map[key] = ""
                elif val_raw == "":
                    if idx < len(tokens) and tokens[idx][0] > seq_indent:
                        item_map[key] = parse_node(tokens[idx][0])
                    else:
                        item_map[key] = None
                else:
                    item_map[key] = parse_scalar(val_raw)
                # Parse additional mapping keys belonging to this sequence item.
                if idx < len(tokens) and tokens[idx][0] > seq_indent:
                    extra_indent = tokens[idx][0]
                    extra_map = parse_map(extra_indent)
                    if not isinstance(extra_map, dict):
                        raise ValueError(f"{path}:{tokens[idx][1]}: expected mapping continuation")
                    overlap = set(item_map) & set(extra_map)
                    if overlap:
                        raise ValueError(f"{path}:{line_no}: duplicate key(s): {sorted(overlap)}")
                    item_map.update(extra_map)
                items.append(item_map)
            except ValueError as err:
                if "expected 'key: value'" in str(err):
                    items.append(parse_scalar(rest))
                else:
                    raise
        return items

    def parse_map(map_indent: int):
        nonlocal idx
        mapping = {}
        while idx < len(tokens):
            indent, line_no, text = tokens[idx]
            if indent < map_indent:
                break
            if indent > map_indent:
                raise ValueError(f"{path}:{line_no}: unexpected indentation inside mapping")
            if text == "-" or text.startswith("- "):
                break
            key, val_raw = split_key_value(text, line_no, path)
            if key in mapping:
                raise ValueError(f"{path}:{line_no}: duplicate key '{key}'")
            idx += 1
            if val_raw in block_indicators:
                if idx < len(tokens) and tokens[idx][2].startswith("__BLOCK__:"):
                    mapping[key] = tokens[idx][2][len("__BLOCK__:"):]
                    idx += 1
                else:
                    mapping[key] = ""
            elif val_raw == "":
                if idx < len(tokens) and tokens[idx][0] > map_indent:
                    mapping[key] = parse_node(tokens[idx][0])
                elif (
                    idx < len(tokens)
                    and tokens[idx][0] == map_indent
                    and (tokens[idx][2] == "-" or tokens[idx][2].startswith("- "))
                ):
                    mapping[key] = parse_seq(map_indent)
                else:
                    mapping[key] = None
            else:
                mapping[key] = parse_scalar(val_raw)
        return mapping

    result = parse_node(0)
    if idx != len(tokens):
        _, line_no, text = tokens[idx]
        raise ValueError(f"{path}:{line_no}: unexpected trailing content: {text}")
    return result


valid_field_types = {"markdown", "textarea", "input", "dropdown", "checkboxes"}

for path in yaml_files:
    try:
        if has_pyyaml:
            data = yaml.safe_load(path.read_text(encoding="utf-8"))
        else:
            data = fallback_parse_yaml(path)
    except Exception as exc:
        sys.exit(f"FAIL: Invalid YAML in {path}: {exc}")

    if not isinstance(data, dict):
        sys.exit(f"FAIL: {path} must contain a top-level YAML mapping")

    if path.name == "config.yml":
        if "blank_issues_enabled" in data and not isinstance(data["blank_issues_enabled"], bool):
            sys.exit(f"FAIL: {path}: blank_issues_enabled must be a boolean")
        links = data.get("contact_links", [])
        if links is not None:
            if not isinstance(links, list):
                sys.exit(f"FAIL: {path}: contact_links must be a list")
            for idx, entry in enumerate(links):
                if not isinstance(entry, dict):
                    sys.exit(f"FAIL: {path}: contact_links[{idx}] must be a mapping")
                for req in ("name", "url", "about"):
                    if not isinstance(entry.get(req), str) or not entry[req].strip():
                        sys.exit(f"FAIL: {path}: contact_links[{idx}].{req} must be a non-empty string")
    else:
        for req in ("name", "description"):
            if not isinstance(data.get(req), str) or not data[req].strip():
                sys.exit(f"FAIL: {path}: '{req}' must be a non-empty string")
        body = data.get("body")
        if not isinstance(body, list) or not body:
            sys.exit(f"FAIL: {path}: 'body' must be a non-empty list")
        for idx, field in enumerate(body):
            if not isinstance(field, dict):
                sys.exit(f"FAIL: {path}: body[{idx}] must be a mapping")
            ftype = field.get("type")
            if ftype not in valid_field_types:
                sys.exit(f"FAIL: {path}: body[{idx}].type '{ftype}' is not a valid GitHub issue form type")
            if not isinstance(field.get("attributes"), dict):
                sys.exit(f"FAIL: {path}: body[{idx}].attributes must be a mapping")

parser_mode = "PyYAML" if has_pyyaml else "stdlib YAML validator"
print(f"OK: {len(yaml_files)} issue template YAML files validated ({parser_mode}).")

print("==> Validating packaging manifests")
cargo_toml_text = pathlib.Path("Cargo.toml").read_text(encoding="utf-8")
ver_match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo_toml_text)
if not ver_match:
    sys.exit("FAIL: Could not read workspace version from Cargo.toml")
workspace_version = ver_match.group(1)

import json
import plistlib

winget_dir = pathlib.Path("packaging/winget")
winget_files = sorted(winget_dir.glob("*.yaml"))
if len(winget_files) != 3:
    sys.exit(f"FAIL: Expected 3 Winget YAML manifests in {winget_dir}, found {len(winget_files)}")
for path in winget_files:
    try:
        data = yaml.safe_load(path.read_text(encoding="utf-8")) if has_pyyaml else fallback_parse_yaml(path)
    except Exception as exc:
        sys.exit(f"FAIL: Invalid Winget YAML in {path}: {exc}")
    if not isinstance(data, dict):
        sys.exit(f"FAIL: {path} must be a YAML mapping")
    if data.get("PackageIdentifier") != "mosmb.LibreGHub":
        sys.exit(f"FAIL: {path}: unexpected PackageIdentifier {data.get('PackageIdentifier')!r}")
    if data.get("PackageVersion") != workspace_version:
        sys.exit(f"FAIL: {path}: PackageVersion {data.get('PackageVersion')!r} != {workspace_version!r}")
    if str(data.get("ManifestVersion")) != "1.6.0":
        sys.exit(f"FAIL: {path}: ManifestVersion {data.get('ManifestVersion')!r} != '1.6.0'")
    if path.name.endswith(".installer.yaml"):
        if data.get("InstallerType") != "portable":
            sys.exit(f"FAIL: {path}: InstallerType must be 'portable'")
        installers = data.get("Installers")
        if not isinstance(installers, list) or not installers:
            sys.exit(f"FAIL: {path}: Installers must be a non-empty list")
        for idx, entry in enumerate(installers):
            sha = str(entry.get("InstallerSha256", ""))
            if not re.fullmatch(r"[0-9a-fA-F]{64}", sha):
                sys.exit(f"FAIL: {path}: Installers[{idx}].InstallerSha256 must be 64 hex chars")

scoop_path = pathlib.Path("packaging/scoop/libreghub.json")
try:
    scoop = json.loads(scoop_path.read_text(encoding="utf-8"))
except json.JSONDecodeError as exc:
    sys.exit(f"FAIL: Invalid JSON in {scoop_path}: {exc}")
for req in ("version", "description", "homepage", "license", "architecture", "bin", "autoupdate"):
    if req not in scoop:
        sys.exit(f"FAIL: {scoop_path}: missing required key '{req}'")
if scoop["version"] != workspace_version:
    sys.exit(f"FAIL: {scoop_path}: version {scoop['version']!r} != {workspace_version!r}")
arch_64 = scoop["architecture"].get("64bit", {})
if len(arch_64.get("url", [])) != len(arch_64.get("hash", [])) or not arch_64.get("url"):
    sys.exit(f"FAIL: {scoop_path}: architecture.64bit url/hash arrays must match and be non-empty")
for idx, h in enumerate(arch_64["hash"]):
    if not re.fullmatch(r"(?:sha256:)?[0-9a-fA-F]{64}", str(h)):
        sys.exit(f"FAIL: {scoop_path}: architecture.64bit.hash[{idx}] must be 64 hex chars")

plist_path = pathlib.Path("packaging/macos/Info.plist")
try:
    plist = plistlib.loads(plist_path.read_bytes())
except Exception as exc:
    sys.exit(f"FAIL: Invalid XML plist in {plist_path}: {exc}")
if plist.get("CFBundleIdentifier") != "org.libreghub.LibreGHub":
    sys.exit(f"FAIL: {plist_path}: unexpected CFBundleIdentifier {plist.get('CFBundleIdentifier')!r}")
if plist.get("CFBundleShortVersionString") != workspace_version:
    sys.exit(f"FAIL: {plist_path}: CFBundleShortVersionString {plist.get('CFBundleShortVersionString')!r} != {workspace_version!r}")
if plist.get("LSMinimumSystemVersion") != "13.0":
    sys.exit(f"FAIL: {plist_path}: LSMinimumSystemVersion must be '13.0'")
if plist.get("NSHighResolutionCapable") is not True:
    sys.exit(f"FAIL: {plist_path}: NSHighResolutionCapable must be true")

desktop_path = pathlib.Path("packaging/linux/libreghub.desktop")
desktop_lines = [l.strip() for l in desktop_path.read_text(encoding="utf-8").splitlines() if l.strip() and not l.strip().startswith("#")]
if not desktop_lines or desktop_lines[0] != "[Desktop Entry]":
    sys.exit(f"FAIL: {desktop_path}: must start with [Desktop Entry]")
desktop_kv = {}
for line in desktop_lines[1:]:
    if "=" not in line:
        sys.exit(f"FAIL: {desktop_path}: malformed entry '{line}'")
    k, v = line.split("=", 1)
    desktop_kv[k.strip()] = v.strip()
for req in ("Type", "Name", "Exec", "Categories", "Terminal"):
    if not desktop_kv.get(req):
        sys.exit(f"FAIL: {desktop_path}: missing required key '{req}'")
if desktop_kv["Type"] != "Application":
    sys.exit(f"FAIL: {desktop_path}: Type must be 'Application'")

ps1_path = pathlib.Path("packaging/windows/install.ps1")
ps1_text = ps1_path.read_text(encoding="utf-8")
if re.search(r"\b(?:Invoke-Expression|iex)\b", ps1_text, re.IGNORECASE):
    sys.exit(f"FAIL: {ps1_path}: forbidden Invoke-Expression/iex usage")
for req_param in ("-LocalDir", "-Uninstall"):
    if req_param.lstrip("-") not in ps1_text:
        sys.exit(f"FAIL: {ps1_path}: missing parameter {req_param}")

bench_ps1_path = pathlib.Path("scripts/bench-windows.ps1")
bench_ps1_text = bench_ps1_path.read_text(encoding="utf-8")
if re.search(r"\b(?:Invoke-Expression|iex)\b", bench_ps1_text, re.IGNORECASE):
    sys.exit(f"FAIL: {bench_ps1_path}: forbidden Invoke-Expression/iex usage")
for req_param in ("-BinDir", "-Markdown", "-Json"):
    if not re.search(rf"\${re.escape(req_param.lstrip('-'))}\b", bench_ps1_text):
        sys.exit(f"FAIL: {bench_ps1_path}: missing parameter {req_param}")
bench_ps1_code_lines = [
    line for line in bench_ps1_text.splitlines()
    if not line.lstrip().startswith("#")
]
if any(re.search(r"Invoke-NativeCommand[^\n]*\$binApp\b", line, re.IGNORECASE) for line in bench_ps1_code_lines):
    sys.exit(f"FAIL: {bench_ps1_path}: GUI binary $binApp must not use Invoke-NativeCommand (use Start-Process -Wait)")
if any(re.search(r"&\s*\$binApp\b", line, re.IGNORECASE) for line in bench_ps1_code_lines):
    sys.exit(f"FAIL: {bench_ps1_path}: GUI binary $binApp must not use '&' call operator (use Start-Process -Wait)")
render_preview_lines = [
    line for line in bench_ps1_code_lines
    if "--render-preview" in line and "Start-Process" in line
]
if not any(
    re.search(r"-Wait\b", line, re.IGNORECASE)
    and re.search(r"-PassThru\b", line, re.IGNORECASE)
    and re.search(r'"`"\$outDir`""', line)
    for line in render_preview_lines
):
    sys.exit(
        f"FAIL: {bench_ps1_path}: --render-preview must launch libreghub.exe via Start-Process -Wait -PassThru with quoted $outDir"
    )


def check_ps1_balanced(path: pathlib.Path, text: str):
    stack = []
    pairs = {"{": "}", "(": ")"}
    i = 0
    n = len(text)
    in_single = False
    in_double = False
    in_block_comment = False
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if in_block_comment:
            if ch == "#" and nxt == ">":
                in_block_comment = False
                i += 2
                continue
            i += 1
            continue
        if in_single:
            if ch == "'" and nxt == "'":
                i += 2
                continue
            if ch == "'":
                in_single = False
            i += 1
            continue
        if in_double:
            if ch == "`" and i + 1 < n:
                i += 2
                continue
            if ch == '"':
                in_double = False
            i += 1
            continue
        if ch == "<" and nxt == "#":
            in_block_comment = True
            i += 2
            continue
        if ch == "#":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "'":
            in_single = True
        elif ch == '"':
            in_double = True
        elif ch in pairs:
            stack.append(pairs[ch])
        elif ch in ("}", ")"):
            if not stack or stack.pop() != ch:
                sys.exit(f"FAIL: {path}: unbalanced '{ch}'")
        i += 1
    if in_single or in_double or in_block_comment:
        sys.exit(f"FAIL: {path}: unterminated string or comment")
    if stack:
        sys.exit(f"FAIL: {path}: unclosed delimiter expecting {stack[-1]!r}")


check_ps1_balanced(bench_ps1_path, bench_ps1_text)

print(f"OK: Winget (3), Scoop (1), Info.plist (1), .desktop (1), install.ps1 (1), and bench-windows.ps1 (1) validated against v{workspace_version}.")
PY

echo "==> Validating packaging scripts"
packaging_scripts=(
  "packaging/linux/install.sh"
  "scripts/package-macos-app.sh"
  "scripts/package-linux-deb.sh"
  "scripts/package-linux-appdir.sh"
  "scripts/bench.sh"
)
for script in "${packaging_scripts[@]}"; do
  bash -n "$script"
  if [[ ! -x "$script" ]]; then
    fail "Packaging script must be executable: $script"
  fi
  if ! grep -q "set -euo pipefail" "$script"; then
    fail "Packaging script must enable 'set -euo pipefail': $script"
  fi
  if grep -Eq '(^|[^[:alnum:]_])eval[[:space:]]' "$script"; then
    fail "Packaging script must not use eval: $script"
  fi
done
if command -v plutil >/dev/null 2>&1; then
  plutil -lint "packaging/macos/Info.plist"
fi
if command -v ruby >/dev/null 2>&1; then
  ruby -c "packaging/homebrew/libreghub.rb" >/dev/null
  echo "OK: ruby -c passed for packaging/homebrew/libreghub.rb."
fi
echo "OK: ${#packaging_scripts[@]} packaging shell scripts validated."

echo "==> Checking internal relative markdown links"
python3 - <<'PY'
import pathlib
import re
import sys

repo_root = pathlib.Path(".").resolve()
docs = [
    pathlib.Path("README.md"),
    pathlib.Path("CONTRIBUTING.md"),
    pathlib.Path("SECURITY.md"),
    pathlib.Path("CODE_OF_CONDUCT.md"),
    pathlib.Path("AGENTS.md"),
    pathlib.Path("CHANGELOG.md"),
    pathlib.Path(".github/PULL_REQUEST_TEMPLATE.md"),
]

inline_code_re = re.compile(r"`[^`]*`")
heading_re = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")


def iter_markdown_links(line: str):
    pos = 0
    n = len(line)
    while pos < n:
        open_br = line.find("[", pos)
        if open_br == -1:
            break
        close_br = line.find("]", open_br + 1)
        if close_br == -1:
            break
        if close_br + 1 >= n or line[close_br + 1] != "(":
            pos = close_br + 1
            continue
        start = close_br + 2
        idx = start
        depth = 1
        while idx < n and depth > 0:
            ch = line[idx]
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
            idx += 1
        if depth != 0:
            pos = start
            continue
        inner = line[start:idx - 1].strip()
        if inner:
            title_match = re.match(r'^(\S+)\s+"[^"]*"$', inner)
            yield title_match.group(1) if title_match else inner.split()[0]
        pos = idx


def slugify(heading: str) -> str:
    text = heading.strip().lower()
    text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"[`*~]", "", text)
    text = re.sub(r"[^a-z0-9\s_-]", "", text)
    text = re.sub(r"\s", "-", text)
    return text


def collect_headings(md_path: pathlib.Path) -> set:
    slugs = set()
    counts = {}
    in_fence = False
    for line in md_path.read_text(encoding="utf-8").splitlines():
        stripped = line.lstrip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        m = heading_re.match(line)
        if m:
            base = slugify(m.group(1))
            if base in counts:
                counts[base] += 1
                slugs.add(f"{base}-{counts[base]}")
            else:
                counts[base] = 0
                slugs.add(base)
    return slugs


checked = 0
errors = []

for doc in docs:
    if not doc.is_file():
        errors.append(f"Missing markdown file: {doc}")
        continue
    in_fence = False
    lines = doc.read_text(encoding="utf-8").splitlines()
    for line_no, line in enumerate(lines, start=1):
        stripped = line.lstrip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        cleaned = inline_code_re.sub("", line)
        for raw_target in iter_markdown_links(cleaned):
            raw_target = raw_target.strip()
            if raw_target.startswith(("http://", "https://", "mailto:")):
                continue
            checked += 1
            if "#" in raw_target:
                path_part, anchor = raw_target.split("#", 1)
            else:
                path_part, anchor = raw_target, ""
            path_part = path_part.split("?", 1)[0]

            if not path_part:
                target = doc
            elif path_part.startswith("/"):
                target = (repo_root / path_part.lstrip("/")).resolve()
            else:
                target = (doc.parent / path_part).resolve()
            if not target.exists():
                errors.append(f"{doc}:{line_no}: broken relative link '{raw_target}'")
                continue

            if anchor and target.is_file() and target.suffix.lower() == ".md":
                headings = collect_headings(target)
                if anchor.lower() not in headings:
                    errors.append(f"{doc}:{line_no}: missing heading anchor '#{anchor}' in {path_part or doc.name}")

if errors:
    for err in errors:
        print(f"FAIL: {err}", file=sys.stderr)
    sys.exit(1)

print(f"OK: {checked} internal relative markdown links verified across {len(docs)} documents.")
PY

echo "==> Checking Rust workspace"
if [[ -f "Cargo.toml" ]]; then
  echo "==> Checking crate architecture boundaries"
  python3 - <<'PY'
import json
import pathlib
import re
import subprocess
import sys

expected_deps = {
    "domain": set(),
    "core-designsystem": set(),
    "hidpp": {"domain"},
    "hid-windows": {"domain", "hidpp"},
    "data": {"domain"},
    "ui": {"domain", "core-designsystem"},
    "win32-shell": set(),
    "app": {"domain", "hidpp", "hid-windows", "data", "core-designsystem", "ui", "win32-shell"},
}

meta_raw = subprocess.check_output(
    ["cargo", "metadata", "--no-deps", "--format-version", "1"],
    text=True,
)
meta = json.loads(meta_raw)
workspace_names = {pkg["name"] for pkg in meta["packages"]}

errors = []
for pkg in meta["packages"]:
    name = pkg["name"]
    if name not in expected_deps:
        errors.append(f"Unexpected workspace crate '{name}' not declared in boundary rules.")
        continue
    local_deps = {
        dep["name"]
        for dep in pkg.get("dependencies", [])
        if dep["name"] in workspace_names and dep.get("kind") in (None, "normal")
    }
    allowed = expected_deps[name]
    forbidden = local_deps - allowed
    if forbidden:
        errors.append(f"Crate '{name}' has forbidden workspace dependencies: {sorted(forbidden)} (allowed: {sorted(allowed)})")
    if local_deps != allowed:
        missing = allowed - local_deps
        if missing:
            errors.append(f"Crate '{name}' is missing expected workspace dependencies: {sorted(missing)}")

missing_crates = set(expected_deps) - workspace_names
if missing_crates:
    errors.append(f"Missing expected workspace crates: {sorted(missing_crates)}")

def strip_rust_comments(text: str) -> str:
    """Strip // and nested /* ... */ comments while preserving newlines and string literals."""
    out = []
    i = 0
    n = len(text)
    block_depth = 0
    in_string = False
    in_char = False
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if block_depth > 0:
            if ch == "/" and nxt == "*":
                block_depth += 1
                i += 2
            elif ch == "*" and nxt == "/":
                block_depth -= 1
                i += 2
            elif ch == "\n":
                out.append("\n")
                i += 1
            else:
                i += 1
            continue
        if in_string:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(nxt)
                i += 2
            elif ch == '"':
                in_string = False
                i += 1
            else:
                i += 1
            continue
        if in_char:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(nxt)
                i += 2
            elif ch == "'":
                in_char = False
                i += 1
            else:
                i += 1
            continue
        if ch == "/" and nxt == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and nxt == "*":
            block_depth = 1
            i += 2
            continue
        if ch == '"':
            in_string = True
            out.append(ch)
            i += 1
            continue
        if ch == "'" and (
            (i + 2 < n and text[i + 2] == "'")
            or (i + 1 < n and text[i + 1] == "\\")
        ):
            in_char = True
            out.append(ch)
            i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def check_thin_root(root_file: pathlib.Path, source: str):
    """Allow only comments, attributes, `mod <ident>;`, and `use ...;` in lib.rs/mod.rs."""
    stripped = strip_rust_comments(source)
    mod_decl_re = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?mod\s+[A-Za-z_][A-Za-z0-9_]*\s*;")
    use_head_re = re.compile(r"(?:pub(?:\([^)]*\))?\s+)?use\s+")
    pos = 0
    n = len(stripped)
    while pos < n:
        while pos < n and stripped[pos].isspace():
            pos += 1
        if pos >= n:
            break
        line_no = stripped.count("\n", 0, pos) + 1
        if stripped.startswith("#![", pos) or stripped.startswith("#[", pos):
            idx = stripped.index("[", pos)
            depth = 1
            idx += 1
            while idx < n and depth > 0:
                if stripped[idx] == "[":
                    depth += 1
                elif stripped[idx] == "]":
                    depth -= 1
                idx += 1
            if depth != 0:
                errors.append(f"{root_file}:{line_no}: unterminated attribute in crate/module root")
                return
            pos = idx
            continue
        mod_match = mod_decl_re.match(stripped, pos)
        if mod_match:
            pos = mod_match.end()
            continue
        use_match = use_head_re.match(stripped, pos)
        if use_match:
            idx = use_match.end()
            brace_depth = 0
            while idx < n:
                ch = stripped[idx]
                if ch == "{":
                    brace_depth += 1
                elif ch == "}":
                    brace_depth -= 1
                    if brace_depth < 0:
                        errors.append(f"{root_file}:{line_no}: unexpected '}}' in use declaration")
                        return
                elif ch == ";" and brace_depth == 0:
                    pos = idx + 1
                    break
                idx += 1
            else:
                errors.append(f"{root_file}:{line_no}: unterminated use declaration in crate/module root")
                return
            continue
        snippet = stripped[pos:].splitlines()[0].strip()
        errors.append(
            f"{root_file}:{line_no}: crate/module root must only declare/re-export modules: {snippet}"
        )
        return


def structural_braces_and_semi(line: str):
    """Return (open_braces, close_braces, first_open_idx, first_semi_idx) outside literals."""
    opens = 0
    closes = 0
    first_open = -1
    first_semi = -1
    i = 0
    n = len(line)
    in_string = False
    in_char = False
    while i < n:
        ch = line[i]
        if in_string:
            if ch == "\\" and i + 1 < n:
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue
        if in_char:
            if ch == "\\" and i + 1 < n:
                i += 2
                continue
            if ch == "'":
                in_char = False
            i += 1
            continue
        if ch == '"':
            in_string = True
        elif ch == "'" and (
            (i + 2 < n and line[i + 2] == "'")
            or (i + 1 < n and line[i + 1] == "\\")
        ):
            in_char = True
        elif ch == "{":
            opens += 1
            if first_open == -1:
                first_open = i
        elif ch == "}":
            closes += 1
        elif ch == ";" and first_semi == -1:
            first_semi = i
        i += 1
    return opens, closes, first_open, first_semi


def strip_leading_attrs(text: str):
    """Strip complete leading #[...] attributes; return (remainder, has_unterminated_attr)."""
    s = text.strip()
    while s.startswith("#["):
        depth = 0
        end = -1
        for idx, ch in enumerate(s[1:], start=1):
            if ch == "[":
                depth += 1
            elif ch == "]":
                depth -= 1
                if depth == 0:
                    end = idx
                    break
        if end == -1:
            return "", True
        s = s[end + 1:].strip()
    return s, False


# Thin crate root (lib.rs / mod.rs) rule: allowlist of comments, attributes, `mod <ident>;`, and `use ...;`.
for root_file in sorted(pathlib.Path("crates").rglob("*.rs")):
    if root_file.name not in ("lib.rs", "mod.rs"):
        continue
    check_thin_root(root_file, root_file.read_text(encoding="utf-8"))

def strip_rust_comments_and_strings(text: str) -> str:
    """Strip // and nested /* ... */ comments plus string/byte-string literals, preserving newlines."""
    out = []
    i = 0
    n = len(text)
    block_depth = 0
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if block_depth > 0:
            if ch == "/" and nxt == "*":
                block_depth += 1
                i += 2
            elif ch == "*" and nxt == "/":
                block_depth -= 1
                i += 2
            elif ch == "\n":
                out.append("\n")
                i += 1
            else:
                i += 1
            continue
        if ch == "/" and nxt == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and nxt == "*":
            block_depth = 1
            i += 2
            continue
        # Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        prev = text[i - 1] if i > 0 else ""
        prev_is_ident = prev.isalnum() or prev == "_"
        if not prev_is_ident:
            raw_start = -1
            if ch == "r":
                raw_start = i + 1
            elif ch in ("b", "c") and nxt == "r":
                raw_start = i + 2
            if raw_start != -1:
                j = raw_start
                while j < n and text[j] == "#":
                    j += 1
                if j < n and text[j] == '"':
                    hashes = j - raw_start
                    closing = '"' + ("#" * hashes)
                    out.append('""')
                    k = j + 1
                    while k < n:
                        if text.startswith(closing, k):
                            k += len(closing)
                            break
                        if text[k] == "\n":
                            out.append("\n")
                        k += 1
                    i = k
                    continue
            if ch in ("b", "c") and nxt == '"':
                out.append('""')
                k = i + 2
                while k < n:
                    if text[k] == "\\" and k + 1 < n:
                        if text[k + 1] == "\n":
                            out.append("\n")
                        k += 2
                        continue
                    if text[k] == '"':
                        k += 1
                        break
                    if text[k] == "\n":
                        out.append("\n")
                    k += 1
                i = k
                continue
        if ch == '"':
            out.append('""')
            k = i + 1
            while k < n:
                if text[k] == "\\" and k + 1 < n:
                    if text[k + 1] == "\n":
                        out.append("\n")
                    k += 2
                    continue
                if text[k] == '"':
                    k += 1
                    break
                if text[k] == "\n":
                    out.append("\n")
                k += 1
            i = k
            continue
        if ch == "'":
            # Skip char literals (including '"', '\'', '\\', '\x41', '\u{...}') without eating lifetimes.
            if i + 2 < n and text[i + 1] != "\\" and text[i + 1] != "\n" and text[i + 2] == "'":
                out.append("''")
                i += 3
                continue
            if i + 1 < n and text[i + 1] == "\\":
                close_idx = text.find("'", i + 3, min(n, i + 16))
                if close_idx != -1 and "\n" not in text[i:close_idx]:
                    out.append("''")
                    i = close_idx + 1
                    continue
        out.append(ch)
        i += 1
    return "".join(out)


# Hardware safety static guard: forbid DFU/firmware/bootloader/engineering/hidden/reset IDs &
# commands in all src/ (exempting #[cfg(test)] blocks and FeatureSafetyPolicy's blocklist range
# definition file for hex-range literals only), and forbid `unsafe` and `allow(unsafe_code)` across
# ALL .rs files under crates/ (including tests/, examples/, benches/, build.rs, and #[cfg(test)])
# except:
#   - crates/hid-windows/src/win32_ffi.rs
#   - crates/hid-windows/src/linux_hidraw.rs
#   - crates/hid-windows/src/macos_iokit.rs
#   - crates/win32-shell/src/win32_gui.rs
#   - crates/win32-shell/src/macos_cocoa.rs
unsafe_allowed_files = {
    pathlib.Path("crates/hid-windows/src/win32_ffi.rs"),
    pathlib.Path("crates/hid-windows/src/linux_hidraw.rs"),
    pathlib.Path("crates/hid-windows/src/macos_iokit.rs"),
    pathlib.Path("crates/win32-shell/src/win32_gui.rs"),
    pathlib.Path("crates/win32-shell/src/macos_cocoa.rs"),
}
forbidden_hex_allow_files = {
    pathlib.Path("crates/hidpp/src/feature_safety.rs"),
}
forbidden_dfu_patterns = [
    (re.compile(r"\b0x[0_]*(?:c[0-3]|d[01]|18[0-9a-f]{2}|1e[0-9a-f]{2})\b", re.IGNORECASE), "DFU/engineering/hidden/reset HID++ feature ID", True),
    (re.compile(r"(?:FeatureId\s*\(|feature_id\s*[:=]\s*)\s*0x[0_]*(?:c[0-9a-f]|d[0-9]|18[0-9a-f]{2}|1e[0-9a-f]{2})\b", re.IGNORECASE), "DFU/bootloader/engineering/hidden HID++ FeatureId", True),
    (re.compile(r"\b(?:dfu_write|flash_firmware|enter_bootloader|firmware_update)\b", re.IGNORECASE), "DFU/firmware command identifier", False),
]
cfg_test_re = re.compile(r"^#\[\s*cfg\s*\(\s*test\s*\)\s*\](.*)$")
for src_file in sorted(pathlib.Path("crates").glob("*/src/**/*.rs")):
    cleaned_source = strip_rust_comments(src_file.read_text(encoding="utf-8"))
    pending_cfg_test = False
    in_cfg_test = False
    brace_depth = 0
    for line_no, code in enumerate(cleaned_source.splitlines(), start=1):
        stripped = code.strip()
        if not stripped:
            continue
        if not in_cfg_test and not pending_cfg_test:
            m = cfg_test_re.match(stripped)
            if m:
                pending_cfg_test = True
                stripped = m.group(1).strip()
                if not stripped:
                    continue
        if pending_cfg_test:
            stripped, _ = strip_leading_attrs(stripped)
            if not stripped:
                continue
            opens, closes, first_open, first_semi = structural_braces_and_semi(stripped)
            if first_open != -1 and (first_semi == -1 or first_open < first_semi):
                delta = opens - closes
                if delta > 0:
                    in_cfg_test = True
                    brace_depth = delta
                pending_cfg_test = False
                continue
            if first_semi != -1:
                # Non-braced #[cfg(test)] item (e.g. `mod tests;` or `use foo;`) ends at `;`.
                pending_cfg_test = False
                trailing = stripped[first_semi + 1:].strip()
                if not trailing:
                    continue
                code = trailing
            else:
                continue
        elif in_cfg_test:
            opens, closes, _, _ = structural_braces_and_semi(stripped)
            brace_depth += opens - closes
            if brace_depth <= 0:
                in_cfg_test = False
                brace_depth = 0
            continue
        for pat, desc, is_hex_guard in forbidden_dfu_patterns:
            if is_hex_guard and src_file in forbidden_hex_allow_files:
                continue
            if pat.search(code):
                errors.append(f"{src_file}:{line_no}: forbidden {desc}: {code.strip()}")

unsafe_word_re = re.compile(r"\bunsafe\b")
allow_unsafe_re = re.compile(r"\ballow\s*\([^)]*\bunsafe_code\b[^)]*\)", re.DOTALL)
for rs_file in sorted(pathlib.Path("crates").rglob("*.rs")):
    if rs_file in unsafe_allowed_files:
        continue
    no_comments_or_strings = strip_rust_comments_and_strings(rs_file.read_text(encoding="utf-8"))
    for line_no, code in enumerate(no_comments_or_strings.splitlines(), start=1):
        if unsafe_word_re.search(code):
            errors.append(f"{rs_file}:{line_no}: forbidden unsafe Rust code: {code.strip()}")
    for match in allow_unsafe_re.finditer(no_comments_or_strings):
        line_no = no_comments_or_strings.count("\n", 0, match.start()) + 1
        snippet = " ".join(match.group(0).split())
        errors.append(f"{rs_file}:{line_no}: forbidden allow(unsafe_code) attribute: {snippet}")

if errors:
    for err in errors:
        print(f"FAIL: {err}", file=sys.stderr)
    sys.exit(1)

print("OK: Crate boundaries, thin lib.rs/mod.rs, and hardware safety static guards passed.")
PY

  echo "Cargo.toml detected; running cargo fmt, clippy, and test."
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  cargo run --quiet --bin libreghub-probe -- --self-test
  cargo run --quiet --bin libreghub-cli -- --mock list --json >/dev/null
  cli_version="$(cargo run --quiet --bin libreghub-cli -- --version)"
  if [[ "$cli_version" != *"0.7.0"* ]]; then
    fail "Expected libreghub-cli --version to report 0.7.0, got: $cli_version"
  fi
  if rustup target list --installed 2>/dev/null | grep -qx "x86_64-pc-windows-gnu"; then
    echo "Checking Windows cross-compile target (x86_64-pc-windows-gnu)."
    cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets -- -D warnings
  fi
  if rustup target list --installed 2>/dev/null | grep -qx "x86_64-unknown-linux-musl"; then
    echo "Checking Linux musl cross-compile target (x86_64-unknown-linux-musl)."
    cargo clippy --target x86_64-unknown-linux-musl --workspace --all-targets -- -D warnings
  fi
  if rustup target list --installed 2>/dev/null | grep -qx "aarch64-unknown-linux-musl"; then
    echo "Checking Linux arm64 musl cross-compile target (aarch64-unknown-linux-musl)."
    cargo clippy --target aarch64-unknown-linux-musl --workspace --all-targets -- -D warnings
  fi
  echo "OK: Cargo checks passed."
else
  echo "INFO: Cargo.toml not found yet; skipping cargo fmt/clippy/test."
fi

end_ns="$(python3 -c 'import time; print(int(time.time() * 1000))')"
elapsed_ms="$((end_ns - start_ns))"
printf 'PASS: All pr-check validations succeeded in %d ms.\n' "$elapsed_ms"
