use ember_engine::{Engine, EngineResult, InputEvent, DEFAULT_PACK};
use minifb::{Key, KeyRepeat, Window, WindowOptions};

const W: usize = 960;
const H: usize = 540;

fn main() {
    let mut window = Window::new("Eeveelution Boot Preview", W, H, WindowOptions::default())
        .expect("Failed to open window");
    window.set_target_fps(60);

    let mut engine = Engine::new(DEFAULT_PACK, W, H).expect("Invalid ember_pack.bin");
    let mut fb = vec![0u32; W * H];

    while window.is_open() && !window.is_key_down(Key::Escape) {
        if window.is_key_pressed(Key::Left, KeyRepeat::No)
            || window.is_key_pressed(Key::A, KeyRepeat::No)
        {
            engine.handle_input(InputEvent::Left);
        }
        if window.is_key_pressed(Key::Right, KeyRepeat::No)
            || window.is_key_pressed(Key::D, KeyRepeat::No)
        {
            engine.handle_input(InputEvent::Right);
        }
        if window.is_key_pressed(Key::Enter, KeyRepeat::No)
            || window.is_key_pressed(Key::Space, KeyRepeat::No)
        {
            engine.handle_input(InputEvent::Confirm);
        }
        if window.is_key_pressed(Key::R, KeyRepeat::No) {
            engine.handle_input(InputEvent::Restart);
        }

        if let EngineResult::Selected(target) = engine.tick(1.0 / 60.0) {
            println!("UEFI Handoff Selected: {:?}", target);
            engine.reset();
        }
        engine.render(&mut fb);
        window.update_with_buffer(&fb, W, H).unwrap();
    }
}
