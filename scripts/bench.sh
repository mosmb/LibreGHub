#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="target/release"
RUNS=10
IDLE_SECS=2
LIVE=0
OUTPUT_FORMAT="text"

usage() {
  cat <<'EOF'
Usage: bench.sh [OPTIONS]

Measure LibreGHub binary sizes, idle daemon memory, CLI latency, raw-wire
self-test latency, and headless Workbench render latency on macOS or Linux.

Options:
  --bin-dir <dir>    Directory containing binaries (default: target/release)
  --runs <N>         Number of CLI latency runs, integer >= 1 (default: 10)
  --idle-secs <S>    Seconds to let --daemon idle before sampling, >= 1 (default: 2)
  --live             Omit --mock when running daemon and CLI checks
  --markdown         Emit Markdown tables ready to paste into README.md
  --json             Emit machine-readable JSON
  -h, --help         Show this help message
EOF
}

fail() {
  printf 'ERROR: %s\n' "$1" >&2
  exit 1
}

require_positive_int() {
  local name="$1"
  local value="$2"
  if [[ ! "$value" =~ ^[1-9][0-9]*$ ]]; then
    fail "$name must be an integer >= 1 (got: $value)"
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bin-dir)
      [[ $# -ge 2 ]] || fail "--bin-dir requires a directory path"
      BIN_DIR="$2"
      shift 2
      ;;
    --runs)
      [[ $# -ge 2 ]] || fail "--runs requires an integer >= 1"
      RUNS="$2"
      shift 2
      ;;
    --idle-secs)
      [[ $# -ge 2 ]] || fail "--idle-secs requires an integer >= 1"
      IDLE_SECS="$2"
      shift 2
      ;;
    --live)
      LIVE=1
      shift
      ;;
    --markdown)
      if [[ "$OUTPUT_FORMAT" == "json" ]]; then
        fail "Choose only one of --markdown or --json"
      fi
      OUTPUT_FORMAT="markdown"
      shift
      ;;
    --json)
      if [[ "$OUTPUT_FORMAT" == "markdown" ]]; then
        fail "Choose only one of --markdown or --json"
      fi
      OUTPUT_FORMAT="json"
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

require_positive_int "--runs" "$RUNS"
require_positive_int "--idle-secs" "$IDLE_SECS"
command -v python3 >/dev/null 2>&1 || fail "python3 is required"
[[ -d "$BIN_DIR" ]] || fail "Binary directory does not exist: $BIN_DIR"

UNAME_S="$(uname -s)"
UNAME_M="$(uname -m)"
case "$UNAME_S" in
  Darwin) OS_TAG="macos" ;;
  Linux) OS_TAG="linux" ;;
  *) fail "Unsupported OS: $UNAME_S (use scripts/bench-windows.ps1 on Windows)" ;;
esac

case "$UNAME_M" in
  arm64|aarch64)
    if [[ "$OS_TAG" == "macos" ]]; then
      ARCH_TAGS=("arm64" "aarch64")
    else
      ARCH_TAGS=("aarch64" "arm64")
    fi
    ;;
  x86_64|amd64)
    ARCH_TAGS=("x86_64" "amd64")
    ;;
  *)
    ARCH_TAGS=("$UNAME_M")
    ;;
esac

resolve_bin() {
  local base="$1"
  local candidate="${BIN_DIR}/${base}"
  if [[ -x "$candidate" && ! -d "$candidate" ]]; then
    printf '%s\n' "$candidate"
    return 0
  fi
  local arch
  for arch in "${ARCH_TAGS[@]}"; do
    candidate="${BIN_DIR}/${base}-${OS_TAG}-${arch}"
    if [[ -x "$candidate" && ! -d "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done
  fail "Executable not found for '${base}' in ${BIN_DIR} (checked ${base} and ${base}-${OS_TAG}-<arch>)"
}

BIN_APP="$(resolve_bin "libreghub")"
BIN_CLI="$(resolve_bin "libreghub-cli")"
BIN_PROBE="$(resolve_bin "libreghub-probe")"

TMPDIR_BENCH="$(mktemp -d)"
DAEMON_PID=""

stop_daemon() {
  local pid="$DAEMON_PID"
  if [[ -z "$pid" ]]; then
    return 0
  fi
  DAEMON_PID=""
  if kill -0 "$pid" 2>/dev/null; then
    kill "$pid" 2>/dev/null || true
    local i=0
    while kill -0 "$pid" 2>/dev/null && [[ "$i" -lt 20 ]]; do
      sleep 0.05
      i=$((i + 1))
    done
    if kill -0 "$pid" 2>/dev/null; then
      kill -9 "$pid" 2>/dev/null || true
    fi
  fi
  wait "$pid" 2>/dev/null || true
}

cleanup() {
  stop_daemon
  if [[ -n "${TMPDIR_BENCH:-}" && -d "$TMPDIR_BENCH" ]]; then
    rm -rf "$TMPDIR_BENCH"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

mkdir -p "$TMPDIR_BENCH/xdg-data" "$TMPDIR_BENCH/xdg-config" "$TMPDIR_BENCH/xdg-state"

DAEMON_ARGS=("--daemon" "--poll-ms" "250")
if [[ "$LIVE" -eq 0 ]]; then
  DAEMON_ARGS=("--daemon" "--mock" "--poll-ms" "250")
fi

XDG_DATA_HOME="$TMPDIR_BENCH/xdg-data" \
XDG_CONFIG_HOME="$TMPDIR_BENCH/xdg-config" \
XDG_STATE_HOME="$TMPDIR_BENCH/xdg-state" \
  "$BIN_APP" "${DAEMON_ARGS[@]}" >"$TMPDIR_BENCH/daemon.out" 2>"$TMPDIR_BENCH/daemon.err" &
DAEMON_PID="$!"

sleep "$IDLE_SECS"

if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
  daemon_err="$(cat "$TMPDIR_BENCH/daemon.err" 2>/dev/null || true)"
  fail "Idle daemon exited prematurely after ${IDLE_SECS}s: ${daemon_err}"
fi

DAEMON_RSS_KB=""
DAEMON_HWM_KB=""
DAEMON_VMSIZE_KB=""
DAEMON_THREADS=""
DAEMON_CPU_PCT=""
DAEMON_FOOTPRINT_KB=""
DAEMON_SOURCE=""

if [[ "$OS_TAG" == "linux" && -r "/proc/${DAEMON_PID}/status" ]]; then
  DAEMON_SOURCE="/proc/<pid>/status"
  DAEMON_RSS_KB="$(awk '/^VmRSS:/ {print $2}' "/proc/${DAEMON_PID}/status")"
  DAEMON_HWM_KB="$(awk '/^VmHWM:/ {print $2}' "/proc/${DAEMON_PID}/status")"
  DAEMON_VMSIZE_KB="$(awk '/^VmSize:/ {print $2}' "/proc/${DAEMON_PID}/status")"
  DAEMON_THREADS="$(awk '/^Threads:/ {print $2}' "/proc/${DAEMON_PID}/status")"
  DAEMON_CPU_PCT="$(ps -p "$DAEMON_PID" -o %cpu= 2>/dev/null | tr -d ' ' || true)"
elif [[ "$OS_TAG" == "macos" ]]; then
  DAEMON_SOURCE="ps+footprint"
  DAEMON_RSS_KB="$(ps -p "$DAEMON_PID" -o rss= 2>/dev/null | tr -d ' ' || true)"
  DAEMON_CPU_PCT="$(ps -p "$DAEMON_PID" -o %cpu= 2>/dev/null | tr -d ' ' || true)"
  DAEMON_THREADS="$(ps -M -p "$DAEMON_PID" 2>/dev/null | awk 'NR>1{c++} END{print c+0}' || true)"
  if command -v footprint >/dev/null 2>&1; then
    footprint_out="$(footprint "$DAEMON_PID" 2>/dev/null || true)"
    DAEMON_FOOTPRINT_KB="$(printf '%s\n' "$footprint_out" | awk '
      /Footprint:/ {
        for (i = 1; i <= NF; i++) {
          if ($i == "Footprint:" && (i + 2) <= NF) {
            val = $(i + 1)
            unit = $(i + 2)
            if (unit == "B") printf "%.2f", val / 1024
            else if (unit == "KB") printf "%s", val
            else if (unit == "MB") printf "%.2f", val * 1024
            else if (unit == "GB") printf "%.2f", val * 1024 * 1024
            exit
          }
        }
      }
    ')"
  fi
fi

stop_daemon

LGHUB_INSTALLED=0
LGHUB_APP_KB=""
LGHUB_PROC_COUNT=0
LGHUB_PROC_RSS_KB=0
LGHUB_NOTE=""

if [[ "$OS_TAG" == "macos" ]]; then
  if [[ -d "/Applications/lghub.app" ]]; then
    LGHUB_INSTALLED=1
    LGHUB_APP_KB="$(du -sk "/Applications/lghub.app" 2>/dev/null | awk '{print $1}' || true)"
  else
    LGHUB_NOTE="not installed"
  fi
  lghub_ps="$(ps -ax -o rss=,comm= 2>/dev/null | awk '{rss=$1; $1=""; if (tolower($0) ~ /lghub/) {count++; sum+=rss}} END {printf "%d %d", count+0, sum+0}' || printf '0 0')"
  LGHUB_PROC_COUNT="$(printf '%s' "$lghub_ps" | awk '{print $1}')"
  LGHUB_PROC_RSS_KB="$(printf '%s' "$lghub_ps" | awk '{print $2}')"
else
  LGHUB_NOTE="not available natively on Linux"
fi

CLI_TIME_L_PEAK_BYTES=""
CLI_TIME_L_MAX_RSS_BYTES=""
if [[ "$OS_TAG" == "macos" && -x "/usr/bin/time" ]]; then
  cli_time_args=("list" "--json")
  if [[ "$LIVE" -eq 0 ]]; then
    cli_time_args=("--mock" "list" "--json")
  fi
  time_err="$TMPDIR_BENCH/cli-time-l.err"
  if XDG_DATA_HOME="$TMPDIR_BENCH/xdg-data" \
     XDG_CONFIG_HOME="$TMPDIR_BENCH/xdg-config" \
     XDG_STATE_HOME="$TMPDIR_BENCH/xdg-state" \
     /usr/bin/time -l "$BIN_CLI" "${cli_time_args[@]}" >/dev/null 2>"$time_err"; then
    CLI_TIME_L_MAX_RSS_BYTES="$(awk '/maximum resident set size/ {print $1; exit}' "$time_err" || true)"
    CLI_TIME_L_PEAK_BYTES="$(awk '/peak memory footprint/ {print $1; exit}' "$time_err" || true)"
  fi
fi

BENCH_OS="$OS_TAG" \
BENCH_ARCH="$UNAME_M" \
BENCH_BIN_APP="$BIN_APP" \
BENCH_BIN_CLI="$BIN_CLI" \
BENCH_BIN_PROBE="$BIN_PROBE" \
BENCH_RUNS="$RUNS" \
BENCH_IDLE_SECS="$IDLE_SECS" \
BENCH_LIVE="$LIVE" \
BENCH_FORMAT="$OUTPUT_FORMAT" \
BENCH_TMPDIR="$TMPDIR_BENCH" \
BENCH_DAEMON_SOURCE="$DAEMON_SOURCE" \
BENCH_DAEMON_RSS_KB="$DAEMON_RSS_KB" \
BENCH_DAEMON_HWM_KB="$DAEMON_HWM_KB" \
BENCH_DAEMON_VMSIZE_KB="$DAEMON_VMSIZE_KB" \
BENCH_DAEMON_THREADS="$DAEMON_THREADS" \
BENCH_DAEMON_CPU_PCT="$DAEMON_CPU_PCT" \
BENCH_DAEMON_FOOTPRINT_KB="$DAEMON_FOOTPRINT_KB" \
BENCH_CLI_TIME_L_PEAK_BYTES="$CLI_TIME_L_PEAK_BYTES" \
BENCH_CLI_TIME_L_MAX_RSS_BYTES="$CLI_TIME_L_MAX_RSS_BYTES" \
BENCH_LGHUB_INSTALLED="$LGHUB_INSTALLED" \
BENCH_LGHUB_APP_KB="$LGHUB_APP_KB" \
BENCH_LGHUB_PROC_COUNT="$LGHUB_PROC_COUNT" \
BENCH_LGHUB_PROC_RSS_KB="$LGHUB_PROC_RSS_KB" \
BENCH_LGHUB_NOTE="$LGHUB_NOTE" \
python3 - <<'PY'
import datetime
import json
import os
import pathlib
import platform
import shutil
import statistics
import subprocess
import sys
import time


def env_opt_float(name: str):
    val = os.environ.get(name, "").strip()
    return float(val) if val else None


def env_opt_int(name: str):
    val = os.environ.get(name, "").strip()
    return int(round(float(val))) if val else None


def kb_to_mib(val):
    return round(val / 1024.0, 2) if val is not None else None


def bytes_to_mib(val):
    return round(val / (1024.0 * 1024.0), 2) if val is not None else None


def stats_ms(samples):
    return {
        "min_ms": round(min(samples), 3),
        "median_ms": round(statistics.median(samples), 3),
        "max_ms": round(max(samples), 3),
    }


def read_host_info(os_tag: str):
    cpu = platform.processor() or os.environ.get("BENCH_ARCH", "unknown")
    cores = os.cpu_count() or 0
    load_avg = None
    try:
        load_avg = [round(x, 2) for x in os.getloadavg()]
    except OSError:
        pass
    if os_tag == "macos":
        try:
            out = subprocess.check_output(
                ["sysctl", "-n", "machdep.cpu.brand_string"],
                stderr=subprocess.DEVNULL,
                text=True,
            ).strip()
            if out:
                cpu = out
        except Exception:
            pass
    elif os_tag == "linux":
        cpuinfo = pathlib.Path("/proc/cpuinfo")
        if cpuinfo.is_file():
            for line in cpuinfo.read_text(encoding="utf-8", errors="ignore").splitlines():
                if line.lower().startswith("model name"):
                    cpu = line.split(":", 1)[1].strip()
                    break
    return {
        "os": os_tag,
        "kernel": platform.release(),
        "arch": os.environ["BENCH_ARCH"],
        "cpu": cpu,
        "cores": cores,
        "load_avg_1m_5m_15m": load_avg,
    }


os_tag = os.environ["BENCH_OS"]
bin_app = os.environ["BENCH_BIN_APP"]
bin_cli = os.environ["BENCH_BIN_CLI"]
bin_probe = os.environ["BENCH_BIN_PROBE"]
runs = int(os.environ["BENCH_RUNS"])
heavy_runs = min(runs, 5)
idle_secs = int(os.environ["BENCH_IDLE_SECS"])
live = os.environ["BENCH_LIVE"] == "1"
fmt = os.environ["BENCH_FORMAT"]
tmp_root = pathlib.Path(os.environ["BENCH_TMPDIR"])

sub_env = dict(os.environ)
sub_env["XDG_DATA_HOME"] = str(tmp_root / "xdg-data")
sub_env["XDG_CONFIG_HOME"] = str(tmp_root / "xdg-config")
sub_env["XDG_STATE_HOME"] = str(tmp_root / "xdg-state")

cli_version = subprocess.check_output(
    [bin_cli, "--version"], env=sub_env, text=True
).strip()

binary_sizes = {}
for key, path_str in (
    ("libreghub", bin_app),
    ("libreghub-cli", bin_cli),
    ("libreghub-probe", bin_probe),
):
    size_bytes = pathlib.Path(path_str).stat().st_size
    binary_sizes[key] = {
        "file": pathlib.Path(path_str).name,
        "bytes": size_bytes,
        "mib": bytes_to_mib(size_bytes),
    }

daemon_rss_kb = env_opt_float("BENCH_DAEMON_RSS_KB")
daemon_hwm_kb = env_opt_float("BENCH_DAEMON_HWM_KB")
daemon_vmsize_kb = env_opt_float("BENCH_DAEMON_VMSIZE_KB")
daemon_footprint_kb = env_opt_float("BENCH_DAEMON_FOOTPRINT_KB")
daemon_cpu_pct = env_opt_float("BENCH_DAEMON_CPU_PCT")
daemon_threads = env_opt_int("BENCH_DAEMON_THREADS")

daemon = {
    "mode": "live" if live else "mock",
    "idle_secs": idle_secs,
    "source": os.environ.get("BENCH_DAEMON_SOURCE") or "unknown",
    "rss_mib": kb_to_mib(daemon_rss_kb),
    "rss_kb": int(round(daemon_rss_kb)) if daemon_rss_kb is not None else None,
    "hwm_mib": kb_to_mib(daemon_hwm_kb),
    "vmsize_mib": kb_to_mib(daemon_vmsize_kb),
    "phys_footprint_mib": kb_to_mib(daemon_footprint_kb),
    "phys_footprint_kb": int(round(daemon_footprint_kb)) if daemon_footprint_kb is not None else None,
    "threads": daemon_threads,
    "cpu_pct": daemon_cpu_pct,
}

cli_args = [bin_cli] + ([] if live else ["--mock"]) + ["list", "--json"]
cli_samples = []
cli_errors = 0
cli_device_count = None
for _ in range(runs):
    t0 = time.perf_counter_ns()
    proc = subprocess.run(cli_args, env=sub_env, capture_output=True, text=True)
    elapsed_ms = (time.perf_counter_ns() - t0) / 1_000_000.0
    if proc.returncode != 0:
        cli_errors += 1
        continue
    try:
        payload = json.loads(proc.stdout)
        if not payload.get("ok", False):
            cli_errors += 1
            continue
        cli_device_count = len(payload.get("devices", []))
    except Exception:
        cli_errors += 1
        continue
    cli_samples.append(elapsed_ms)

if not cli_samples:
    sys.exit("ERROR: All libreghub-cli benchmark runs failed.")

cli_peak_bytes = env_opt_int("BENCH_CLI_TIME_L_PEAK_BYTES")
cli_max_rss_bytes = env_opt_int("BENCH_CLI_TIME_L_MAX_RSS_BYTES")
cli_bench = {
    "command": "libreghub-cli " + ("" if live else "--mock ") + "list --json",
    "runs": runs,
    "errors": cli_errors,
    "device_count": cli_device_count,
    **stats_ms(cli_samples),
    "peak_memory_footprint_mib": bytes_to_mib(cli_peak_bytes),
    "peak_memory_footprint_bytes": cli_peak_bytes,
    "max_rss_mib": bytes_to_mib(cli_max_rss_bytes),
    "max_rss_bytes": cli_max_rss_bytes,
}

probe_samples = []
probe_errors = 0
probe_meta = {}
for _ in range(heavy_runs):
    t0 = time.perf_counter_ns()
    proc = subprocess.run(
        [bin_probe, "--self-test", "--json"], env=sub_env, capture_output=True, text=True
    )
    elapsed_ms = (time.perf_counter_ns() - t0) / 1_000_000.0
    if proc.returncode != 0:
        probe_errors += 1
        continue
    try:
        payload = json.loads(proc.stdout)
        if not payload.get("all_passed", False):
            probe_errors += 1
            continue
        probe_meta = {
            "passed_count": payload.get("passed_count"),
            "total_scenarios": payload.get("total_scenarios"),
            "total_frames_exchanged": payload.get("total_frames_exchanged"),
            "total_checks_passed": payload.get("total_checks_passed"),
        }
    except Exception:
        probe_errors += 1
        continue
    probe_samples.append(elapsed_ms)

if not probe_samples:
    sys.exit("ERROR: All libreghub-probe --self-test benchmark runs failed.")

probe_bench = {
    "command": "libreghub-probe --self-test --json",
    "runs": heavy_runs,
    "errors": probe_errors,
    **probe_meta,
    **stats_ms(probe_samples),
}

render_samples = []
render_errors = 0
render_views = None
render_bytes = None
for idx in range(heavy_runs):
    out_dir = tmp_root / f"preview-{idx}"
    out_dir.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter_ns()
    proc = subprocess.run(
        [bin_app, "--render-preview", str(out_dir)],
        env=sub_env,
        capture_output=True,
        text=True,
    )
    elapsed_ms = (time.perf_counter_ns() - t0) / 1_000_000.0
    pngs = sorted(out_dir.glob("*.png"))
    if proc.returncode != 0 or not pngs or any(p.stat().st_size == 0 for p in pngs):
        render_errors += 1
    else:
        render_views = len(pngs)
        render_bytes = sum(p.stat().st_size for p in pngs)
        render_samples.append(elapsed_ms)
    shutil.rmtree(out_dir, ignore_errors=True)

if not render_samples:
    sys.exit("ERROR: All libreghub --render-preview benchmark runs failed.")

render_stats = stats_ms(render_samples)
per_frame_median_ms = round(render_stats["median_ms"] / render_views, 3) if render_views else None
render_bench = {
    "command": "libreghub --render-preview <tmpdir>",
    "runs": heavy_runs,
    "errors": render_errors,
    "views": render_views,
    "total_output_mib": bytes_to_mib(render_bytes),
    "per_frame_median_ms": per_frame_median_ms,
    **render_stats,
}

total_binary_bytes = sum(info["bytes"] for info in binary_sizes.values())
total_binary_mib = bytes_to_mib(total_binary_bytes)
lghub_installed = os.environ["BENCH_LGHUB_INSTALLED"] == "1"
lghub_app_kb = env_opt_float("BENCH_LGHUB_APP_KB")
lghub_proc_count = int(os.environ.get("BENCH_LGHUB_PROC_COUNT", "0") or 0)
lghub_proc_rss_kb = env_opt_float("BENCH_LGHUB_PROC_RSS_KB") or 0.0
lghub_disk_mib = kb_to_mib(lghub_app_kb)
install_ratio_live = (
    round((lghub_app_kb * 1024.0) / total_binary_bytes, 1)
    if lghub_installed and lghub_app_kb and total_binary_bytes > 0
    else None
)
GHUB_REF_INSTALL_MIB = 648.14
install_ratio_ref = (
    round((GHUB_REF_INSTALL_MIB * 1024.0 * 1024.0) / total_binary_bytes, 1)
    if total_binary_bytes > 0
    else None
)
lghub = {
    "installed": lghub_installed,
    "app_disk_mib": lghub_disk_mib,
    "running_processes": lghub_proc_count,
    "running_rss_mib": kb_to_mib(lghub_proc_rss_kb) if lghub_proc_count > 0 else 0.0,
    "install_ratio_vs_live": install_ratio_live,
    "reference_ghub_2026_8_mib": GHUB_REF_INSTALL_MIB,
    "install_ratio_vs_ref_2026_8": install_ratio_ref,
    "note": os.environ.get("BENCH_LGHUB_NOTE") or ("installed" if lghub_installed else "not installed"),
}

result = {
    "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "version": cli_version,
    "mode": "live" if live else "mock",
    "host": read_host_info(os_tag),
    "binary_sizes": binary_sizes,
    "total_binary_bytes": total_binary_bytes,
    "total_binary_mib": total_binary_mib,
    "daemon_idle": daemon,
    "cli_list": cli_bench,
    "probe_self_test": probe_bench,
    "render_preview": render_bench,
    "logitech_ghub": lghub,
}

if fmt == "json":
    print(json.dumps(result, indent=2))
    sys.exit(0)

rss_label = "RSS" if os_tag == "macos" else "VmRSS"
if daemon["phys_footprint_mib"] is not None:
    daemon_mem_label = (
        f"{daemon['phys_footprint_mib']:.2f} MiB phys_footprint"
        + (f" / {daemon['rss_mib']:.2f} MiB RSS" if daemon["rss_mib"] is not None else "")
    )
else:
    rss_str = f"{daemon['rss_mib']:.2f} MiB {rss_label}" if daemon["rss_mib"] is not None else "n/a"
    daemon_mem_label = (
        rss_str
        + (f" ({daemon['hwm_mib']:.2f} MiB VmHWM)" if daemon["hwm_mib"] is not None else "")
    )
threads_str = (
    f"{daemon['threads']} {'thread' if daemon['threads'] == 1 else 'threads'}"
    if daemon["threads"] is not None
    else "n/a"
)
cpu_str = f"{daemon['cpu_pct']:.1f}%" if daemon["cpu_pct"] is not None else "n/a"
cli_mem_str = (
    f"{cli_bench['peak_memory_footprint_mib']:.2f} MiB peak footprint"
    if cli_bench["peak_memory_footprint_mib"] is not None
    else "n/a"
)
lghub_disk_str = (
    f"{lghub['app_disk_mib']:.2f} MiB app"
    if lghub["app_disk_mib"] is not None
    else "n/a app size"
)
lghub_str = (
    f"{lghub_disk_str}, {lghub['running_processes']} procs, {lghub['running_rss_mib']:.2f} MiB RSS"
    if lghub["installed"]
    else lghub["note"]
)

if fmt == "markdown":
    print(f"### LibreGHub benchmark ({result['host']['os']} {result['host']['arch']}, `{result['version']}`, {result['mode']} mode)")
    print()
    print(f"Host: `{result['host']['cpu']}` ({result['host']['cores']} cores, kernel `{result['host']['kernel']}`, load `{result['host']['load_avg_1m_5m_15m']}`).")
    print()
    print("| Metric | Value | Details |")
    print("| --- | --- | --- |")
    for key in ("libreghub", "libreghub-cli", "libreghub-probe"):
        info = binary_sizes[key]
        print(f"| Binary size (`{key}`) | {info['mib']:.2f} MiB | `{info['file']}` ({info['bytes']:,} bytes) |")
    ratio_str = (
        f"{lghub['install_ratio_vs_live']:.1f}x smaller than live G HUB"
        if lghub["install_ratio_vs_live"] is not None
        else f"{lghub['install_ratio_vs_ref_2026_8']:.1f}x smaller than G HUB 2026.8 ({lghub['reference_ghub_2026_8_mib']:.2f} MiB ref)"
    )
    print(f"| Total binary size (all 3) | {total_binary_mib:.2f} MiB | {total_binary_bytes:,} bytes ({ratio_str}) |")
    print(f"| Idle `--daemon` memory | {daemon_mem_label} | {daemon['idle_secs']} s idle, `{daemon['source']}`, {threads_str}, {cpu_str} CPU |")
    print(f"| CLI `list --json` latency | {cli_bench['median_ms']:.2f} ms median | min {cli_bench['min_ms']:.2f} ms, max {cli_bench['max_ms']:.2f} ms ({cli_bench['runs']} runs, {cli_bench['errors']} errors, {cli_bench['device_count']} devices, peak mem: {cli_mem_str}) |")
    print(f"| `probe --self-test` latency | {probe_bench['median_ms']:.2f} ms median | min {probe_bench['min_ms']:.2f} ms, max {probe_bench['max_ms']:.2f} ms ({probe_bench['runs']} runs, {probe_bench['errors']} errors, {probe_bench['passed_count']}/{probe_bench['total_scenarios']} scenarios, {probe_bench['total_frames_exchanged']} frames) |")
    per_frame_str = f"{render_bench['per_frame_median_ms']:.2f} ms/frame, " if render_bench["per_frame_median_ms"] is not None else ""
    print(f"| `--render-preview` latency | {render_bench['median_ms']:.2f} ms median | {per_frame_str}min {render_bench['min_ms']:.2f} ms, max {render_bench['max_ms']:.2f} ms ({render_bench['runs']} runs, {render_bench['errors']} errors, {render_bench['views']} PNGs, {render_bench['total_output_mib']:.2f} MiB) |")
    print(f"| Logitech G HUB (host check) | {lghub_str} | optional side-by-side detection |")
    sys.exit(0)

print(f"LibreGHub benchmark ({result['version']}, {result['mode']} mode)")
print(f"Host: {result['host']['os']} {result['host']['arch']} | {result['host']['cpu']} ({result['host']['cores']} cores) | kernel {result['host']['kernel']} | load {result['host']['load_avg_1m_5m_15m']}")
print()
print("Binary sizes:")
for key in ("libreghub", "libreghub-cli", "libreghub-probe"):
    info = binary_sizes[key]
    print(f"  {key:<16} {info['mib']:>6.2f} MiB  ({info['bytes']:>10,} bytes)  {info['file']}")
print(f"  {'total':<16} {total_binary_mib:>6.2f} MiB  ({total_binary_bytes:>10,} bytes)  ({lghub['install_ratio_vs_ref_2026_8']:.1f}x vs G HUB 2026.8 ref)")
print()
print(f"Idle daemon ({daemon['idle_secs']} s, {daemon['source']}):")
print(f"  Memory           {daemon_mem_label}")
print(f"  Threads / CPU    {threads_str} / {cpu_str}")
print()
print("Latencies:")
print(f"  CLI list --json  {cli_bench['median_ms']:>7.2f} ms median  (min {cli_bench['min_ms']:.2f}, max {cli_bench['max_ms']:.2f}, n={cli_bench['runs']}, errors={cli_bench['errors']}, peak={cli_mem_str})")
print(f"  Probe self-test  {probe_bench['median_ms']:>7.2f} ms median  (min {probe_bench['min_ms']:.2f}, max {probe_bench['max_ms']:.2f}, n={probe_bench['runs']}, errors={probe_bench['errors']}, {probe_bench['passed_count']}/{probe_bench['total_scenarios']} scenarios, {probe_bench['total_frames_exchanged']} frames)")
per_frame_txt = f"{render_bench['per_frame_median_ms']:.2f} ms/frame, " if render_bench["per_frame_median_ms"] is not None else ""
print(f"  Render preview   {render_bench['median_ms']:>7.2f} ms median  ({per_frame_txt}min {render_bench['min_ms']:.2f}, max {render_bench['max_ms']:.2f}, n={render_bench['runs']}, errors={render_bench['errors']}, {render_bench['views']} PNGs, {render_bench['total_output_mib']:.2f} MiB)")
print()
print(f"Logitech G HUB:    {lghub_str}")
PY
