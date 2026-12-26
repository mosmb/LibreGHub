#!/usr/bin/env bash
set -euo pipefail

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


def parse_scalar(raw: str):
    val = raw.strip()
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
        leading = len(line) - len(line.lstrip(" "))
        if "\t" in line[:leading]:
            raise ValueError(f"{path}:{line_no}: tab character used for indentation")
        content = line[leading:].rstrip()
        if content.endswith("|") or content.endswith(">"):
            # Consume block scalar lines indented deeper than current line.
            key_part = content[:-1].rstrip()
            if key_part.endswith(":"):
                tokens.append((leading, line_no, content))
                block_lines = []
                j = i + 1
                while j < len(raw_lines):
                    nxt = raw_lines[j]
                    if not nxt.strip():
                        block_lines.append("")
                        j += 1
                        continue
                    nxt_indent = len(nxt) - len(nxt.lstrip(" "))
                    if nxt_indent <= leading:
                        break
                    if "\t" in nxt[:nxt_indent]:
                        raise ValueError(f"{path}:{j + 1}: tab character used for indentation")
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
                if val_raw in {"|", ">"}:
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
            if val_raw in {"|", ">"}:
                if idx < len(tokens) and tokens[idx][2].startswith("__BLOCK__:"):
                    mapping[key] = tokens[idx][2][len("__BLOCK__:"):]
                    idx += 1
                else:
                    mapping[key] = ""
            elif val_raw == "":
                if idx < len(tokens) and tokens[idx][0] > map_indent:
                    mapping[key] = parse_node(tokens[idx][0])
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
PY

echo "==> Checking internal relative markdown links"
python3 - <<'PY'
import pathlib
import re
import sys

docs = [
    pathlib.Path("README.md"),
    pathlib.Path("CONTRIBUTING.md"),
    pathlib.Path("SECURITY.md"),
    pathlib.Path("CODE_OF_CONDUCT.md"),
    pathlib.Path("AGENTS.md"),
]

link_re = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
inline_code_re = re.compile(r"`[^`]*`")
heading_re = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")


def slugify(heading: str) -> str:
    text = heading.strip().lower()
    text = re.sub(r"[`*_~]", "", text)
    text = re.sub(r"[^a-z0-9\s-]", "", text)
    text = re.sub(r"\s+", "-", text)
    text = re.sub(r"-+", "-", text)
    return text.strip("-")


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
        for match in link_re.finditer(cleaned):
            raw_target = match.group(1).strip()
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
  echo "Cargo.toml detected; running cargo fmt, clippy, and test."
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  echo "OK: Cargo checks passed."
else
  echo "INFO: Cargo.toml not found yet; skipping cargo fmt/clippy/test."
fi

end_ns="$(python3 -c 'import time; print(int(time.time() * 1000))')"
elapsed_ms="$((end_ns - start_ns))"
printf 'PASS: All pr-check validations succeeded in %d ms.\n' "$elapsed_ms"
