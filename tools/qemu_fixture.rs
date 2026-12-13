#![no_std]
#![no_main]

#[unsafe(no_mangle)]
pub extern "efiapi" fn efi_main(_: usize, _: usize) -> usize {
    #[cfg(fixture_arch_error)]
    let (marker, status) = (
        b"ARCH CHILD RETURNED ERROR\n".as_slice(),
        (1 << (usize::BITS - 1)) | 1,
    );
    #[cfg(fixture_arch)]
    let (marker, status) = (b"ARCH FALLBACK STARTED\n".as_slice(), 0);
    #[cfg(fixture_windows)]
    let (marker, status) = (b"WINDOWS LOADER STARTED\n".as_slice(), 0);
    for &byte in marker {
        unsafe { core::arch::asm!("out dx, al", in("dx") 0xe9_u16, in("al") byte) };
    }
    status
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
