#![no_std]

pub mod pack;
pub mod render;

use pack::{
    SpritePack, SPRITE_AMBER_CRYSTAL, SPRITE_AMBER_DRONE, SPRITE_CYAN_CRYSTAL, SPRITE_CYAN_DRONE,
    SPRITE_DRONE,
};
use render::{
    clear, draw_jump_pose, draw_radial_glow, draw_rect, draw_sprite, draw_stone, draw_text,
};

pub static DEFAULT_PACK: &[u8] = include_bytes!("../../../build/ember_pack.bin");
const CHARACTER_SCALE: f32 = 4.0;
const INTRO_OFFSET: i32 = 28;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OsTarget {
    Arch,
    Windows,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InputEvent {
    Left,
    Right,
    Confirm,
    Restart,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineResult {
    Running,
    Selected(OsTarget),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    IntroDrop,
    Pullback,
    Select,
    Absorb,
    EvolveFlash,
    ExitPose,
    ExitJump,
    Done,
}

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rgb: u32,
    size: i32,
    life: f32,
    max_life: f32,
    trail: bool,
}

pub struct Engine<'a> {
    pack: SpritePack<'a>,
    w: usize,
    h: usize,
    phase: Phase,
    t: f32,
    global_t: f32,
    selected: OsTarget,
    drone_y: f32,
    drone_vy: f32,
    landed: bool,
    land_t: f32,
    stone_reveal: f32,
    evo_x: f32,
    evo_y: f32,
    evo_vx: f32,
    evo_vy: f32,
    show_evo_sil: bool,
    flash: f32,
    rng: u32,
    particles: [Particle; 64],
}

fn sin_approx(mut x: f32) -> f32 {
    const PI: f32 = 3.14159265;
    const TWO_PI: f32 = 6.28318530;
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    let b = 4.0 / PI;
    let c = -4.0 / (PI * PI);
    let abs_x = if x < 0.0 { -x } else { x };
    let y = b * x + c * x * abs_x;
    let abs_y = if y < 0.0 { -y } else { y };
    0.225 * (y * abs_y - y) + y
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + 1.57079632)
}

impl<'a> Engine<'a> {
    pub fn new(pack_bytes: &'a [u8], w: usize, h: usize) -> Option<Self> {
        let pack = SpritePack::new(pack_bytes)?;
        pack.meta(SPRITE_CYAN_CRYSTAL)?;
        let mut engine = Self {
            pack,
            w,
            h,
            phase: Phase::IntroDrop,
            t: 0.0,
            global_t: 0.0,
            selected: OsTarget::Arch,
            drone_y: -120.0,
            drone_vy: 0.0,
            landed: false,
            land_t: 0.0,
            stone_reveal: 0.0,
            evo_x: (w / 2) as f32,
            evo_y: (h / 2 + 64) as f32,
            evo_vx: 0.0,
            evo_vy: 0.0,
            show_evo_sil: false,
            flash: 0.0,
            rng: 0x1337_cafe,
            particles: [Particle {
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                rgb: 0,
                size: 0,
                life: 0.0,
                max_life: 1.0,
                trail: false,
            }; 64],
        };
        engine.reset();
        Some(engine)
    }

    pub fn reset(&mut self) {
        self.phase = Phase::IntroDrop;
        self.t = 0.0;
        self.global_t = 0.0;
        self.selected = OsTarget::Arch;
        self.drone_y = -120.0;
        self.drone_vy = 0.0;
        self.landed = false;
        self.land_t = 0.0;
        self.stone_reveal = 0.0;
        self.evo_x = (self.w / 2) as f32;
        self.evo_y = (self.h / 2 + 64) as f32;
        self.evo_vx = 0.0;
        self.evo_vy = 0.0;
        self.show_evo_sil = false;
        self.flash = 0.0;
        for p in self.particles.iter_mut() {
            p.life = 0.0;
        }
    }

    pub fn return_to_selection(&mut self, target: OsTarget) {
        self.reset();
        self.phase = Phase::Select;
        self.selected = target;
        self.stone_reveal = 1.0;
    }

    fn stone_offset(&self) -> i32 {
        (self.w / 4).min(255) as i32
    }

    fn sprite_scale(&self, scale: f32) -> i32 {
        let limit = if self.h < 600 { 3 } else { 4 };
        ((scale + 0.5) as i32).clamp(1, limit) * 256
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0xffff) as f32 / 65535.0
    }

    fn spawn(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        rgb: u32,
        size: i32,
        life: f32,
        trail: bool,
    ) {
        for p in self.particles.iter_mut() {
            if p.life <= 0.0 {
                *p = Particle {
                    x,
                    y,
                    vx,
                    vy,
                    rgb,
                    size,
                    life,
                    max_life: life,
                    trail,
                };
                return;
            }
        }
    }

    pub fn handle_input(&mut self, ev: InputEvent) {
        match ev {
            InputEvent::Left => {
                if self.phase == Phase::Select {
                    self.selected = OsTarget::Arch;
                }
            }
            InputEvent::Right => {
                if self.phase == Phase::Select {
                    self.selected = OsTarget::Windows;
                }
            }
            InputEvent::Confirm => {
                if self.phase == Phase::Select {
                    self.phase = Phase::Absorb;
                    self.t = 0.0;
                }
            }
            InputEvent::Restart => self.reset(),
        }
    }

    pub fn tick(&mut self, dt: f32) -> EngineResult {
        self.global_t += dt;
        let idle_cycle = 20.0 * core::f32::consts::PI;
        if self.global_t >= idle_cycle {
            self.global_t -= idle_cycle;
        }
        self.t += dt;
        if self.flash > 0.0 {
            self.flash = (self.flash - dt * 3.6).max(0.0);
        }

        for p in self.particles.iter_mut() {
            if p.life > 0.0 {
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                p.vx *= 0.95;
                p.vy *= 0.95;
                p.life -= dt;
            }
        }

        let cx = (self.w / 2) as f32;
        let ground_y = (self.h / 2 + 64) as f32;
        let char_cy = ground_y - 58.0;

        match self.phase {
            Phase::IntroDrop => {
                if !self.landed {
                    let intro_ground = ground_y + INTRO_OFFSET as f32;
                    let fall_scale = (intro_ground + 120.0) / 454.0;
                    self.drone_vy += 2600.0 * fall_scale * dt;
                    self.drone_y += self.drone_vy * dt;
                    if self.drone_y >= intro_ground {
                        self.drone_y = intro_ground;
                        if self.drone_vy > 220.0 * fall_scale {
                            self.drone_vy = -self.drone_vy * 0.24;
                        } else {
                            self.drone_vy = 0.0;
                            self.landed = true;
                            self.land_t = 0.0;
                        }
                    }
                } else {
                    self.land_t += dt;
                    if self.land_t >= 0.42 {
                        self.phase = Phase::Pullback;
                        self.t = 0.0;
                    }
                }
            }
            Phase::Pullback => {
                let p = (self.t / 0.58).min(1.0);
                let inv = 1.0 - p;
                let e = 1.0 - inv * inv * inv;
                self.stone_reveal = e;
                if p >= 1.0 {
                    self.stone_reveal = 1.0;
                    self.phase = Phase::Select;
                    self.t = 0.0;
                }
            }
            Phase::Select => {}
            Phase::Absorb => {
                let p = (self.t / 0.34).min(1.0);
                let offset = self.stone_offset() as f32;
                let sx = if self.selected == OsTarget::Arch {
                    cx - offset
                } else {
                    cx + offset
                };
                let sy = (self.h / 2 + 4) as f32;
                let rgb = if self.selected == OsTarget::Arch {
                    0x00fa_cc15
                } else {
                    0x0038_bdf8
                };
                let r1 = (self.next_rand() - 0.5) * 30.0;
                let r2 = (self.next_rand() - 0.5) * 30.0;
                self.spawn(
                    sx + r1,
                    sy + r2,
                    (cx - sx) * 2.8,
                    (char_cy - sy) * 2.8,
                    rgb,
                    4,
                    0.32,
                    false,
                );
                if p >= 1.0 {
                    self.phase = Phase::EvolveFlash;
                    self.t = 0.0;
                    self.flash = 0.5;
                }
            }
            Phase::EvolveFlash => {
                let p = (self.t / 0.62).min(1.0);
                let phase_angle = p * p * 18.0 + p * 7.0;
                self.show_evo_sil = ((phase_angle as i32) & 1) == 1;
                if p >= 1.0 {
                    self.phase = Phase::ExitPose;
                    self.t = 0.0;
                    self.evo_x = cx;
                    self.evo_y = ground_y;
                    self.flash = 0.85;
                    let rgb = if self.selected == OsTarget::Arch {
                        0x00fa_cc15
                    } else {
                        0x0038_bdf8
                    };
                    for i in 0..24 {
                        let ang = (i as f32) * 0.2618;
                        let spd = 160.0 + self.next_rand() * 200.0;
                        let c = if i % 2 == 0 { 0x00ff_ffff } else { rgb };
                        self.spawn(
                            cx,
                            char_cy,
                            cos_approx(ang) * spd,
                            sin_approx(ang) * spd - 30.0,
                            c,
                            5,
                            0.5,
                            false,
                        );
                    }
                }
            }
            Phase::ExitPose => {
                if self.t >= 0.34 {
                    self.phase = Phase::ExitJump;
                    self.t = 0.0;
                    let speed = 760.0 * (cx + 160.0) / 640.0;
                    self.evo_vx = if self.selected == OsTarget::Arch {
                        -speed
                    } else {
                        speed
                    };
                    self.evo_vy = -410.0;
                }
            }
            Phase::ExitJump => {
                let previous_x = self.evo_x;
                let previous_y = self.evo_y;
                self.evo_vy += 960.0 * dt;
                self.evo_x += self.evo_vx * dt;
                self.evo_y += self.evo_vy * dt;
                let (rgb, tail) = if self.selected == OsTarget::Arch {
                    (0x00fa_cc15, 38.0)
                } else {
                    (0x0038_bdf8, 62.0)
                };
                for along in [0.25, 0.75] {
                    let x = previous_x + (self.evo_x - previous_x) * along
                        - self.evo_vx.signum() * tail;
                    let y = previous_y + (self.evo_y - previous_y) * along - 66.0;
                    let drift = (self.next_rand() - 0.5) * 68.0;
                    let life = 0.24 + self.next_rand() * 0.14;
                    self.spawn(
                        x,
                        y + drift * 0.18,
                        -self.evo_vx * 0.055,
                        drift,
                        rgb,
                        5,
                        life,
                        true,
                    );
                }
                if self.evo_x < -160.0 || self.evo_x > (self.w as f32 + 160.0) {
                    self.phase = Phase::Done;
                }
            }
            Phase::Done => return EngineResult::Selected(self.selected),
        }

        EngineResult::Running
    }

    pub fn render(&self, fb: &mut [u32]) {
        clear(fb, 0x0000_0000);
        let cx = (self.w / 2) as i32;
        let ground_y = (self.h / 2 + 64) as i32;
        let char_cy = ground_y - 58;
        let flip = self.selected == OsTarget::Windows;

        if matches!(self.phase, Phase::Pullback | Phase::Select | Phase::Absorb) {
            let rev = self.stone_reveal;
            let slide = ((1.0 - rev) * 90.0) as i32;
            let bob = (sin_approx(self.global_t * 3.1) * 7.0) as i32;
            let lf = self.phase != Phase::Pullback && self.selected == OsTarget::Arch;
            let rf = self.phase != Phase::Pullback && self.selected == OsTarget::Windows;

            let mut la = (rev * if lf { 255.0 } else { 155.0 }) as u8;
            let mut ra = (rev * if rf { 255.0 } else { 155.0 }) as u8;
            if self.phase == Phase::Absorb {
                let fade = ((1.0 - (self.t / 0.34).min(1.0)) * 255.0) as u8;
                if self.selected == OsTarget::Arch {
                    la = 255;
                    ra = fade;
                } else {
                    ra = 255;
                    la = fade;
                }
            }

            let offset = self.stone_offset();
            let lx = cx - offset - slide;
            let rx = cx + offset + slide;
            let y = (self.h / 2 + 18) as i32 + bob;

            if la > 4 {
                draw_radial_glow(fb, self.w, self.h, lx, y - 30, 80, 0x00fa_cc15, la / 2);
                draw_stone(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_AMBER_CRYSTAL,
                    lx,
                    y,
                    la,
                );
            }
            if ra > 4 {
                draw_radial_glow(fb, self.w, self.h, rx, y - 30, 80, 0x0038_bdf8, ra / 2);
                draw_stone(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_CYAN_CRYSTAL,
                    rx,
                    y,
                    ra,
                );
            }
            if self.phase == Phase::Select {
                draw_text(
                    fb,
                    self.w,
                    self.h,
                    lx,
                    ground_y - 14,
                    b"ARCH LINUX",
                    if lf { 0x00fa_cc15 } else { 0x0038_3e48 },
                );
                draw_text(
                    fb,
                    self.w,
                    self.h,
                    rx,
                    ground_y - 14,
                    b"WINDOWS",
                    if rf { 0x0038_bdf8 } else { 0x0038_3e48 },
                );
            }
        }

        let sc_fp = self.sprite_scale(CHARACTER_SCALE);
        match self.phase {
            Phase::IntroDrop => {
                draw_sprite(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_DRONE,
                    cx,
                    self.drone_y as i32,
                    sc_fp,
                    false,
                    false,
                    255,
                );
            }
            Phase::Pullback => {
                let lift = ((1.0 - self.stone_reveal) * INTRO_OFFSET as f32) as i32;
                draw_sprite(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_DRONE,
                    cx,
                    ground_y + lift,
                    sc_fp,
                    false,
                    false,
                    255,
                );
            }
            Phase::Select => {
                let bob = (sin_approx(self.global_t * 4.5) * 2.0) as i32;
                draw_sprite(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_DRONE,
                    cx,
                    ground_y + bob,
                    sc_fp,
                    flip,
                    false,
                    255,
                );
            }
            Phase::Absorb => {
                let p = (self.t / 0.34).min(1.0);
                let rgb = if self.selected == OsTarget::Arch {
                    0x00fa_cc15
                } else {
                    0x0038_bdf8
                };
                draw_radial_glow(
                    fb,
                    self.w,
                    self.h,
                    cx,
                    char_cy,
                    72 + (p * 44.0) as i32,
                    rgb,
                    140,
                );
                let white = p > 0.58 || (p > 0.28 && (((self.t * 28.0) as i32) & 1) == 0);
                draw_sprite(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    SPRITE_DRONE,
                    cx,
                    ground_y,
                    sc_fp,
                    flip,
                    white,
                    255,
                );
            }
            Phase::EvolveFlash => {
                let p = (self.t / 0.62).min(1.0);
                let rgb = if self.selected == OsTarget::Arch {
                    0x00fa_cc15
                } else {
                    0x0038_bdf8
                };
                draw_radial_glow(fb, self.w, self.h, cx, char_cy, 128, rgb, 140);
                draw_radial_glow(
                    fb,
                    self.w,
                    self.h,
                    cx,
                    char_cy,
                    80,
                    0x00ff_ffff,
                    190 + (self.flash * 60.0) as u8,
                );
                if self.show_evo_sil {
                    let evo_id = if self.selected == OsTarget::Arch {
                        SPRITE_AMBER_DRONE
                    } else {
                        SPRITE_CYAN_DRONE
                    };
                    let ms = self.sprite_scale(CHARACTER_SCALE * (0.76 + 0.32 * p));
                    draw_sprite(
                        fb, self.w, self.h, &self.pack, evo_id, cx, ground_y, ms, flip, true, 255,
                    );
                } else {
                    let ms = self.sprite_scale(CHARACTER_SCALE * (1.04 - 0.30 * p));
                    draw_sprite(
                        fb,
                        self.w,
                        self.h,
                        &self.pack,
                        SPRITE_DRONE,
                        cx,
                        ground_y,
                        ms,
                        flip,
                        true,
                        255,
                    );
                }
            }
            Phase::ExitPose => {
                let evo_id = if self.selected == OsTarget::Arch {
                    SPRITE_AMBER_DRONE
                } else {
                    SPRITE_CYAN_DRONE
                };
                if self.selected == OsTarget::Arch {
                    draw_radial_glow(fb, self.w, self.h, cx, char_cy, 112, 0x0031_2e81, 150);
                    draw_radial_glow(fb, self.w, self.h, cx, char_cy, 62, 0x00fa_cc15, 75);
                } else {
                    draw_radial_glow(fb, self.w, self.h, cx, char_cy, 104, 0x0038_bdf8, 135);
                }
                draw_radial_glow(
                    fb,
                    self.w,
                    self.h,
                    cx,
                    char_cy,
                    84,
                    0x00ff_ffff,
                    (self.flash * 70.0) as u8,
                );
                let crouch = smoothstep((self.t - 0.17) / 0.17);
                draw_jump_pose(
                    fb,
                    self.w,
                    self.h,
                    &self.pack,
                    evo_id,
                    cx,
                    ground_y,
                    sc_fp,
                    flip,
                    -0.17 * crouch,
                    (7.0 * crouch) as i32,
                );
            }
            Phase::ExitJump => {
                let evo_id = if self.selected == OsTarget::Arch {
                    SPRITE_AMBER_DRONE
                } else {
                    SPRITE_CYAN_DRONE
                };
                let gx = self.evo_x as i32;
                let gy = self.evo_y as i32;
                let halo = if self.selected == OsTarget::Arch {
                    0x0031_2e81
                } else {
                    0x0038_bdf8
                };
                draw_radial_glow(fb, self.w, self.h, gx, gy - 66, 72, halo, 110);
                let push = smoothstep(self.t / 0.085);
                let tuck = smoothstep((self.t - 0.085) / 0.18);
                let reach = smoothstep((self.t - 0.43) / 0.26);
                let stretch = -0.17 + 0.29 * push - 0.21 * tuck + 0.15 * reach;
                let lean = (7.0 + 15.0 * push - 10.0 * tuck + 5.0 * reach) as i32;
                draw_jump_pose(
                    fb, self.w, self.h, &self.pack, evo_id, gx, gy, sc_fp, flip, stretch, lean,
                );
            }
            Phase::Done => {}
        }

        for p in self.particles.iter() {
            if p.life > 0.0 {
                let remaining = (p.life / p.max_life).min(1.0);
                let x = p.x as i32;
                let y = p.y as i32;
                if p.trail {
                    let fade = remaining * remaining;
                    draw_radial_glow(
                        fb,
                        self.w,
                        self.h,
                        x,
                        y,
                        5 + (4.0 * remaining) as i32,
                        p.rgb,
                        (135.0 * fade) as u8,
                    );
                    draw_rect(fb, self.w, self.h, x, y, 2, 2, p.rgb, (205.0 * fade) as u8);
                } else {
                    draw_rect(
                        fb,
                        self.w,
                        self.h,
                        x - p.size / 2,
                        y - p.size / 2,
                        p.size,
                        p.size,
                        p.rgb,
                        (255.0 * remaining) as u8,
                    );
                }
            }
        }
    }
}

fn smoothstep(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    #[test]
    fn both_jumps_render_and_finish_at_the_selected_target() {
        for target in [OsTarget::Arch, OsTarget::Windows] {
            let mut engine = Engine::new(DEFAULT_PACK, 960, 540).unwrap();
            let mut frame = std::vec![0; 960 * 540];
            engine.return_to_selection(target);
            engine.handle_input(InputEvent::Confirm);
            let mut jump_frames = 0;
            let mut result = EngineResult::Running;
            for _ in 0..180 {
                result = engine.tick(1.0 / 60.0);
                if engine.phase == Phase::ExitJump {
                    engine.render(&mut frame);
                    jump_frames += 1;
                }
                if result != EngineResult::Running {
                    break;
                }
            }
            assert!(jump_frames > 30);
            assert_eq!(result, EngineResult::Selected(target));
        }
    }
}
