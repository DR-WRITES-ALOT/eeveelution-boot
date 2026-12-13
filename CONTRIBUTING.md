# Contributing

Open an issue for bugs or design proposals, or send a pull request from a fork.
Include the affected build, firmware or QEMU version, reproduction steps,
expected behavior, and any EFI status shown. Keep device identifiers, keys,
and recovery credentials out of logs.

Run `cargo test --locked -p ember_engine` and `python3 tools/test_qemu.py`
for changes to boot behavior. Regenerate the pack with
`python3 tools/make_theme.py` after changing the theme. Submit original or
compatibly licensed artwork and include its source and license.
