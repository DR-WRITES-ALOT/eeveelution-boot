# Architecture

Firmware starts the Rust UEFI application. It opens GOP and renders the
shared engine into a RAM framebuffer. The presenter converts RGB/BGR
ordering and copies scanlines using the firmware pitch. A UEFI timer paces
the loop while keyboard polling drives the engine's state machine.

The engine reads the embedded, versioned sprite pack, animates the intro,
selection, transformation, and exit, then returns a Linux or Windows target.
The desktop preview uses the same engine and pack.

The bootloader clears the screen, enumerates SimpleFileSystem handles, and
appends configured EFI filenames to each matching partition device path.
It calls LoadImage and StartImage. If a loader fails or returns, firmware
text displays the status. Enter resumes selection and Esc exits.

The QEMU suite uses generated test EFI apps on a separate temporary ESP to
exercise absent, invalid, and returning loaders without a physical disk.
