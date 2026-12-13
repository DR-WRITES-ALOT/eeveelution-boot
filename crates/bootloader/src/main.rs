#![no_std]
#![no_main]

use core::{arch::x86_64::_rdtsc, mem::MaybeUninit, panic::PanicInfo, slice, time::Duration};
use ember_engine::{Engine, EngineResult, InputEvent, OsTarget};
use uefi::{
    CStr16, Event, Result, Status, boot, cstr16, entry,
    proto::{
        BootPolicy,
        console::{
            gop::{GraphicsOutput, ModeInfo, PixelFormat},
            text::{Key, ScanCode},
        },
        device_path::{
            DevicePath, LoadedImageDevicePath,
            build::{DevicePathBuilder, media::FilePath},
        },
        media::fs::SimpleFileSystem,
    },
    system,
};

include!(concat!(env!("OUT_DIR"), "/boot_config.rs"));
const PACK: &[u8] = include_bytes!("../../../build/ember_pack.bin");
const FPS: u32 = 60;
const FRAME_PERIOD: Duration = Duration::from_nanos(10_000_000_u64.div_ceil(FPS as u64) * 100);

#[entry]
fn main() -> Status {
    run().map_or_else(|error| error.status(), |()| Status::SUCCESS)
}

fn run() -> Result {
    boot::set_watchdog_timer(0, 0, None)?;
    let mut resume = None;
    loop {
        let Some(target) = select(resume)? else {
            return Ok(());
        };
        let outcome = chainload(target);
        resume = Some(target);
        if !recover(target, outcome)? {
            return Ok(());
        }
    }
}

fn select(resume: Option<OsTarget>) -> Result<Option<OsTarget>> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>()?;
    let mut gop = unsafe {
        boot::open_protocol::<GraphicsOutput>(
            boot::OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            boot::OpenProtocolAttributes::GetProtocol,
        )
    }?;
    let mode = gop
        .modes()
        .filter_map(|mode| {
            let rank = mode_rank(mode.info())?;
            Some((rank, mode))
        })
        .max_by_key(|(rank, _)| *rank)
        .ok_or(Status::UNSUPPORTED)?
        .1;
    let info = *mode.info();
    if info.resolution() != gop.current_mode_info().resolution()
        || info.pixel_format() != gop.current_mode_info().pixel_format()
    {
        if let Err(error) = gop.set_mode(&mode)
            && mode_rank(&gop.current_mode_info()).is_none()
        {
            return Err(error);
        }
    }
    let info = gop.current_mode_info();
    let (width, height) = info.resolution();
    let len = width.checked_mul(height).ok_or(Status::OUT_OF_RESOURCES)?;
    let pages = len
        .checked_mul(size_of::<u32>())
        .ok_or(Status::OUT_OF_RESOURCES)?
        .div_ceil(4096);
    let mut engine = Engine::new(PACK, width, height).ok_or(Status::COMPROMISED_DATA)?;
    if let Some(target) = resume {
        engine.return_to_selection(target);
    }
    let ram = boot::allocate_pages(
        boot::AllocateType::AnyPages,
        boot::MemoryType::LOADER_DATA,
        pages,
    )?;
    let pixels = ram.as_ptr().cast::<u32>();
    unsafe { pixels.write_bytes(0, len) };
    let pixels = unsafe { slice::from_raw_parts_mut(pixels, len) };
    let outcome = animate(&mut gop, &info, &mut engine, pixels);
    let _ = unsafe { boot::free_pages(ram, pages) };
    outcome
}

fn mode_rank(info: &ModeInfo) -> Option<(bool, bool, bool, usize)> {
    let (w, h) = info.resolution();
    if !matches!(info.pixel_format(), PixelFormat::Rgb | PixelFormat::Bgr)
        || w < 640
        || h < 480
        || info.stride() < w
    {
        return None;
    }
    Some((
        (w, h) == (1920, 1080),
        w * 9 == h * 16,
        w <= 1920 && h <= 1080,
        w * h,
    ))
}

fn animate(
    gop: &mut GraphicsOutput,
    info: &ModeInfo,
    engine: &mut Engine<'_>,
    pixels: &mut [u32],
) -> Result<Option<OsTarget>> {
    let (w, h) = info.resolution();
    let stride = info.stride();
    let pitch = stride
        .checked_mul(size_of::<u32>())
        .ok_or(Status::DEVICE_ERROR)?;
    let mut frame = gop.frame_buffer();
    let required = (h - 1)
        .checked_mul(pitch)
        .and_then(|offset| offset.checked_add(w * 4));
    if !required.is_some_and(|size| size <= frame.size()) {
        return Err(Status::DEVICE_ERROR.into());
    }
    let destination = frame.as_mut_ptr().cast::<u32>();
    if !destination.is_aligned() {
        return Err(Status::DEVICE_ERROR.into());
    }
    let rgb = info.pixel_format() == PixelFormat::Rgb;
    let start = unsafe { _rdtsc() };
    boot::stall(Duration::from_millis(50));
    let frame_cycles = (unsafe { _rdtsc() }.saturating_sub(start) / 3).max(1);
    let mut timer = [unsafe {
        boot::create_event(boot::EventType::TIMER, boot::Tpl::APPLICATION, None, None)?
    }];
    let outcome =
        boot::set_timer(&timer[0], boot::TimerTrigger::Periodic(FRAME_PERIOD)).and_then(|()| {
            frame_loop(
                engine,
                pixels,
                destination,
                w,
                stride,
                rgb,
                &mut timer,
                frame_cycles,
            )
        });
    let [timer] = timer;
    let _ = boot::close_event(timer);
    pixels.fill(0);
    present(pixels, destination, w, stride, false);
    outcome
}

fn frame_loop(
    engine: &mut Engine<'_>,
    pixels: &mut [u32],
    destination: *mut u32,
    width: usize,
    stride: usize,
    rgb: bool,
    timer: &mut [Event],
    frame_cycles: u64,
) -> Result<Option<OsTarget>> {
    let mut last_tick = unsafe { _rdtsc() }.saturating_sub(frame_cycles);
    loop {
        for _ in 0..16 {
            match system::with_stdin(|input| input.read_key())? {
                None => break,
                Some(Key::Special(ScanCode::ESCAPE)) => return Ok(None),
                Some(key) => {
                    if let Some(event) = input_event(key) {
                        engine.handle_input(event);
                    }
                }
            }
        }
        let now = unsafe { _rdtsc() };
        let elapsed = now.saturating_sub(last_tick);
        let steps = elapsed / frame_cycles;
        if steps > 0 {
            last_tick = now - elapsed % frame_cycles;
            for _ in 0..steps.min(8) {
                if let EngineResult::Selected(target) = engine.tick(1.0 / FPS as f32) {
                    return Ok(Some(target));
                }
            }
            engine.render(pixels);
            present(pixels, destination, width, stride, rgb);
        }
        boot::wait_for_event(timer).map_err(|error| error.status())?;
    }
}

fn present(pixels: &[u32], destination: *mut u32, width: usize, stride: usize, rgb: bool) {
    for (y, row) in pixels.chunks_exact(width).enumerate() {
        let scanline = destination.wrapping_add(y * stride);
        let (blocks, tail) = row.as_chunks::<8>();
        for (x, &block) in blocks.iter().enumerate() {
            let block = if rgb {
                block.map(|pixel| pixel.swap_bytes() >> 8)
            } else {
                block
            };
            unsafe {
                scanline
                    .cast::<[u32; 8]>()
                    .wrapping_add(x)
                    .write_volatile(block)
            };
        }
        let tail_start = width - tail.len();
        for (x, &pixel) in tail.iter().enumerate() {
            let pixel = if rgb { pixel.swap_bytes() >> 8 } else { pixel };
            unsafe { scanline.wrapping_add(tail_start + x).write_volatile(pixel) };
        }
    }
}

fn input_event(key: Key) -> Option<InputEvent> {
    match key {
        Key::Special(ScanCode::LEFT) => Some(InputEvent::Left),
        Key::Special(ScanCode::RIGHT) => Some(InputEvent::Right),
        Key::Printable(c) => match char::from(c) {
            'a' | 'A' => Some(InputEvent::Left),
            'd' | 'D' => Some(InputEvent::Right),
            '\r' | ' ' => Some(InputEvent::Confirm),
            _ => None,
        },
        _ => None,
    }
}

fn chainload(target: OsTarget) -> Status {
    let paths = match target {
        OsTarget::Arch => ARCH_PATHS,
        OsTarget::Windows => WINDOWS_PATHS,
    };
    let handles =
        match boot::locate_handle_buffer(boot::SearchType::from_proto::<SimpleFileSystem>()) {
            Ok(handles) => handles,
            Err(error) => return error.status(),
        };
    let mut status = Status::NOT_FOUND;
    let mut buffer = [MaybeUninit::uninit(); 4096];
    for &path_name in paths {
        for &handle in handles.iter() {
            match load_on(handle, path_name, &mut buffer) {
                Ok(image) => match boot::start_image(image) {
                    Ok(()) => return Status::SUCCESS,
                    Err(error) => {
                        let _ = boot::unload_image(image);
                        status = error.status();
                    }
                },
                Err(error) if error.status() != Status::NOT_FOUND => status = error.status(),
                Err(_) => {}
            }
        }
    }
    status
}

fn load_on(
    handle: uefi::Handle,
    path_name: &CStr16,
    buffer: &mut [MaybeUninit<u8>],
) -> Result<uefi::Handle> {
    let base = unsafe {
        boot::open_protocol::<DevicePath>(
            boot::OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            boot::OpenProtocolAttributes::GetProtocol,
        )
    }?;
    if let Some(esp) = ESP {
        use uefi::proto::device_path::media::{HardDrive, PartitionSignature};
        if !base.node_iter().any(|node| {
            <&HardDrive>::try_from(node)
                .is_ok_and(|drive| drive.partition_signature() == PartitionSignature::Guid(esp))
        }) {
            return Err(Status::NOT_FOUND.into());
        }
    }
    let mut builder = DevicePathBuilder::with_buf(buffer);
    for node in base.node_iter() {
        builder = builder.push(&node).map_err(|_| Status::BAD_BUFFER_SIZE)?;
    }
    let device_path = builder
        .push(&FilePath { path_name })
        .and_then(DevicePathBuilder::finalize)
        .map_err(|_| Status::BAD_BUFFER_SIZE)?;
    drop(base);
    let current = boot::open_protocol_exclusive::<LoadedImageDevicePath>(boot::image_handle())?;
    if current
        .as_bytes()
        .eq_ignore_ascii_case(device_path.as_bytes())
    {
        return Err(Status::NOT_FOUND.into());
    }
    drop(current);
    boot::load_image(
        boot::image_handle(),
        boot::LoadImageSource::FromDevicePath {
            device_path,
            boot_policy: BootPolicy::ExactMatch,
        },
    )
}

fn recover(target: OsTarget, outcome: Status) -> Result<bool> {
    use core::fmt::Write;
    use uefi::proto::console::text::Color;

    let _ = system::with_stdin(|input| input.reset(false));
    system::with_stdout(|output| -> Result {
        output.set_color(Color::LightGray, Color::Black)?;
        output.clear()?;
        let _ = output.enable_cursor(false);
        let os = match target {
            OsTarget::Arch => "Arch Linux",
            OsTarget::Windows => "Windows",
        };
        let message = match outcome {
            Status::NOT_FOUND => "EFI loader not found",
            Status::SUCCESS => "EFI loader returned",
            _ => "EFI loader failed",
        };
        write!(output, "{os}: {message} [{outcome:?}]\n\nEnter / Space  Return to selection\nEsc            Exit to firmware\n")
            .map_err(|_| Status::DEVICE_ERROR.into())
    })?;
    loop {
        match system::with_stdin(|input| input.read_key())? {
            Some(Key::Special(ScanCode::ESCAPE)) => return Ok(false),
            Some(key) if input_event(key) == Some(InputEvent::Confirm) => return Ok(true),
            _ => boot::stall(Duration::from_millis(16)),
        }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
