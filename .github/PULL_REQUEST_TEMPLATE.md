## Summary

Describe what changed and why.

## Verification

- [ ] `./scripts/pr-check.sh` passed locally (paste output summary below)
- [ ] Tested with deterministic mock transport or real hardware (specify which; mark N/A for docs-only changes)

## Hardware safety checklist

- [ ] No firmware update, bootloader, or DFU flashing commands were added or exposed
- [ ] HID++ 2.0 feature discovery and packet-length validation remain enforced before every write (or N/A)
- [ ] Onboard memory profiles are read and backed up before writes (or N/A)
- [ ] Unrecognized feature IDs fail closed to read-only mode (or N/A)

## Repository hygiene

- [ ] No `.github/workflows/` or GitHub Actions files added
- [ ] All code, docs, and commit messages are in English
- [ ] Unmeasured performance numbers are labeled clearly as design targets
- [ ] Changes stay scoped to one concern and history is rebased on `origin/main`
