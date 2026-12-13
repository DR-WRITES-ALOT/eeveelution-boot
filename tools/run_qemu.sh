#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd -- "$root"

qemu=${QEMU:-qemu-system-x86_64}
code=${OVMF_CODE:-}
vars=${OVMF_VARS:-}
if [[ -z "$code" && -z "$vars" ]]; then
    for firmware in /usr/share/OVMF /usr/share/edk2/ovmf /usr/share/edk2/x64; do
        for suffix in _4M ''; do
            if [[ -f "$firmware/OVMF_CODE$suffix.fd" && -f "$firmware/OVMF_VARS$suffix.fd" ]]; then
                code="$firmware/OVMF_CODE$suffix.fd"
                vars="$firmware/OVMF_VARS$suffix.fd"
                break 2
            fi
        done
    done
fi
if [[ ! -f "$code" || ! -f "$vars" ]]; then
    echo 'Set OVMF_CODE and OVMF_VARS to a matching non-Secure-Boot OVMF pair.' >&2
    exit 1
fi
for tool in "$qemu" sfdisk mformat mmd mcopy; do
    if ! command -v "$tool" >/dev/null; then
        echo "Required tool missing: $tool" >&2
        exit 1
    fi
done

efi=${EFI_BINARY:-}
if [[ -z "$efi" ]]; then
    cargo build-uefi
    efi=${CARGO_TARGET_DIR:-target}/x86_64-unknown-uefi/release/bootloader.efi
fi
if [[ ! -f "$efi" ]]; then
    echo "EFI file not found: $efi" >&2
    exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
disk="$tmp/esp.img"
fat="$disk@@1048576"
truncate -s 66M "$disk"
sfdisk "$disk" >/dev/null <<'EOF'
label: gpt
start=2048, size=131072, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B
EOF
mformat -i "$fat" -T 131072 -F ::
mmd -i "$fat" ::/EFI ::/EFI/BOOT
mcopy -i "$fat" "$efi" ::/EFI/BOOT/BOOTX64.EFI
cp -- "$vars" "$tmp/vars.fd"

"$qemu" -machine q35,accel=tcg -m 256 -vga std -nic none -serial none -monitor none \
    -drive "if=pflash,unit=0,format=raw,readonly=on,file=$code" \
    -drive "if=pflash,unit=1,format=raw,file=$tmp/vars.fd" \
    -drive "format=raw,file=$disk" -boot order=c -no-reboot "$@"
