# Eeveelution Boot

A silent, animated x86-64 UEFI selector for Linux and Windows. Pick an amber
or cyan crystal and watch the drone power up before firmware starts your
existing OS loader.

![Desktop preview of both boot choices](docs/demo.gif)

[Download v0.1.0](https://github.com/DR-WRITES-ALOT/eeveelution-boot/releases/tag/v0.1.0)

| Where | Expected result |
| --- | --- |
| Desktop preview | Replay the animation for either crystal without booting another OS. |
| QEMU | Try the UEFI controls in a disposable VM and see the missing-loader recovery screen when no OS is attached. |
| Hardware | The selected crystal launches the corresponding existing OS loader when its path is configured. |

## Try it

```sh
cargo run --locked --release -p preview
rustup target add x86_64-unknown-uefi
cargo build-uefi
bash tools/run_qemu.sh
```

The VM launcher needs QEMU, OVMF, mtools, and sfdisk. It creates a temporary
FAT EFI System Partition and a disposable firmware variable store. With no
OS attached, either choice should reach the missing-loader recovery screen.

Use **Left/A** or **Right/D** to select, **Enter/Space** to confirm, and
**Esc** to return control to firmware. **R** replays the desktop preview.

## Configure loaders

Set these environment variables before building. The Linux and Windows
values are semicolon-separated paths in priority order.

| Variable | Default |
| --- | --- |
| `EEVEELUTION_BOOT_LINUX_PATHS` | `\EFI\systemd\systemd-bootx64.efi;\EFI\arch\grubx64.efi;\EFI\Linux\arch-linux.efi` |
| `EEVEELUTION_BOOT_WINDOWS_PATHS` | `\EFI\Microsoft\Boot\bootmgfw.efi` |
| `EEVEELUTION_BOOT_ESP_GUID` | Scan firmware-visible filesystems. Set a GPT partition GUID to restrict both choices. |

The removable fallback path `\EFI\BOOT\BOOTX64.EFI` is reserved for USB
testing and is rejected as a chainload target. Configure a distinct OS
loader path. The application passes the EFI device path to firmware.
Use a self-contained UKI or a loader that supplies its own kernel options.

## Test on hardware

Copy `target/x86_64-unknown-uefi/release/bootloader.efi` to
`EFI/BOOT/BOOTX64.EFI` on a spare FAT32 USB drive. Choose the USB from your
firmware's one-time boot menu. Keep your original firmware entries available
and test both OS choices before changing the default boot order.

The build is unsigned. For Secure Boot, use a signature trusted by your
firmware. Keep your BitLocker recovery key available if Windows uses drive
encryption. If a choice fails, record its EFI status, press Esc, and restart
through the original OS entry with the USB removed.

The predecessor was tested on a Lenovo laptop with GRUB and Windows Boot
Manager. See CI for verification of this public build.

## Develop

```sh
python3 tools/make_theme.py
cargo test --locked -p ember_engine
python3 tools/test_qemu.py
```

See [architecture](docs/ARCHITECTURE.md), [boot troubleshooting](docs/TROUBLESHOOTING.md),
and [contributing](CONTRIBUTING.md).
The code and original theme generator are distributed under the MIT license.
