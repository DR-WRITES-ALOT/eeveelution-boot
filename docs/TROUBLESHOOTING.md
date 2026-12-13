# Boot troubleshooting

| What you see | What to check |
| --- | --- |
| USB is missing from the firmware menu | Confirm FAT32, the UEFI boot menu, and `EFI/BOOT/BOOTX64.EFI` on the USB. |
| Firmware reports a security violation before the animation | Verify the selector's signature against your firmware's Secure Boot trust policy. |
| `EFI loader not found [NOT_FOUND]` | Compare the existing firmware entry's path to the configured loader paths. If you specified an ESP GUID, verify it is the partition GUID. |
| `EFI loader failed` | Record the bracketed EFI status and try the existing OS entry independently. Check the firmware trust policy and whether you pointed at the correct EFI application. |
| GRUB or another boot menu appears | That loader now owns the screen. For direct Linux boot, configure a maintained UKI with its kernel arguments embedded. |
| BitLocker recovery appears | Boot using the original Windows entry and follow the Windows recovery procedure if prompted. |

If the selector remains on screen, press Esc to return control to firmware.
For a USB test, unplug the drive and use the original OS entry on the next boot.
If you separately changed the firmware boot order, move the original entry
back to the top in firmware setup. Keep the original EFI files available.

For a bug report, include the commit or EFI checksum, firmware version,
selected OS, last visible stage, exact EFI status, and whether the original
boot entry works. Share loader paths and a redacted partition layout when they
matter. Keep recovery keys and device serial numbers private.
