# Security policy

LibreGHub interacts directly with USB HID hardware. Both software vulnerabilities and unsafe hardware writes are treated as security issues.

## Supported versions

LibreGHub is Pre-V1 (`v0.6.0`). Security and hardware-safety fixes target `main` and the latest Pre-V1 release.

| Branch or version | Supported |
| --- | --- |
| `main` (Pre-V1 development) | Yes |
| `v0.6.0` (latest Pre-V1 release) | Yes |
| `< 0.6.0` | No |

## Reporting a vulnerability

Do not open a public GitHub issue for security vulnerabilities or unsafe HID++ write paths.

Report issues privately through GitHub private vulnerability reporting on `mosmb/LibreGHub` (`https://github.com/mosmb/LibreGHub/security/advisories/new`). If private advisories are unavailable, contact the repository maintainer (`@mosmb`) directly through GitHub before disclosing details publicly.

Include the following details in your report:

- Commit SHA or version under test.
- Affected crate, module, or workflow.
- Device model, USB VID/PID, and connection mode if the issue involves hardware.
- Minimal reproduction steps and expected versus actual behavior.
- Any risk of bricking, permanent onboard profile corruption, or local privilege escalation.

LibreGHub is a community open-source project without a paid bug bounty program. Maintainers review reports on a best-effort basis and coordinate fixes before public disclosure.

## Hardware safety policy

Every change to LibreGHub must preserve these hard invariants:

1. **No firmware updates or DFU flashing.** Firmware update, bootloader, and DFU flashing commands are permanently out of scope and must never be added or exposed.
2. **Strict HID++ 2.0 validation.** Every write must pass feature discovery and packet-length validation before sending bytes to a device.
3. **Read-and-backup before write.** Onboard memory profiles must be read and backed up locally before writing modifications.
4. **Fail closed.** Writes to unrecognized feature IDs are refused. If protocol verification fails, the device stays read-only.

## Safe debugging guidelines

- Never experiment with undocumented bootloader, DFU, or raw flash commands on consumer hardware.
- Strip serial numbers and host metadata before sharing USB descriptors or logs.
- Use the built-in deterministic HID++ mock transport (`--mock`) and raw-wire self-test (`libreghub-probe --self-test`) for automated tests and protocol edge cases.
