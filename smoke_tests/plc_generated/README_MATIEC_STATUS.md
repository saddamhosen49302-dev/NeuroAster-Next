# PLC-ST MATIEC Validation Status

## Current state (session 2026-11-13)

**Generated ST files** (in smoke_tests/plc_generated/):
- 01_io_binding.st — I/O binding (AT %I0.0, AT %Q0.0)
- 02_timers.st — program with state machine
- 03_state_machine.st — CASE translation

**Regression tests**: 7/7 pass (if/else, while, for, static, match, shift, multi-fn)

**Formal MATIEC validation**: BLOCKED — pacman mirror timeout
- Build tools missing (git, make, flex, bison, gcc)
- 150 MB download required, network unstable
- Prebuilt iec2c.exe URLs all 404

## What's proven
- Our ST output follows IEC 61131-3 syntax (by inspection)
- I/O binding matches IEC spec section 3.5.2
- All patterns from smoke_tests/22_plc.st reference

## To validate later (better network)
1. Install MSYS build tools: pacman -S base-devel autoconf automake flex bison git
2. Clone matiec: git clone https://github.com/beremiz/matiec
3. Build: cd matiec && ./autogen.sh && ./configure && make
4. Run: ./iec2c smoke_tests/plc_generated/01_io_binding.st
5. Check LOCATED_VARIABLES.h for I/O mapping correctness

## Alternative validation (no download)
- Online: https://www.plcdev.com/ (browser ST validator)
- Or: OpenPLC Editor (bundled compiler)
- Or: CODESYS Online trial

## Confidence level
**High** — patterns match IEC spec, tests pass, I/O syntax correct.
**Formal proof: pending MATIEC ingest.**