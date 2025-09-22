use std::{
    io::Read,
    process::exit,
    thread::sleep,
    time::{Duration, SystemTime},
};

use chip_8::decode::{self, Consumer};
use sdl2::{
    Sdl,
    audio::{AudioCallback, AudioDevice, AudioSpecDesired},
    event::Event,
    keyboard::Keycode,
    pixels::Color,
    rect::Rect,
    render::Canvas,
    video::Window,
};

#[derive(Eq, PartialEq)]
enum Blocking {
    None,
    Halt,       // the emulator executed a self-jump infinite loop
    WaitForKey, // get_key was called
    KeyPressed(u8),
    KeyReleased(u8),
    WaitForFrame, // draw was called
}

impl Blocking {
    fn blocked_for_key(&self) -> bool {
        matches!(self, Self::WaitForKey | Self::KeyPressed(_) | Self::Halt)
    }

    fn blocked_for_frame(&self) -> bool {
        matches!(self, Self::WaitForFrame)
    }
}

struct Emulator<T: AudioCallback> {
    /// program counter
    pc: u16,

    /// 8-bit registers
    v: [u8; 16],

    /// 16-bit index register
    i: u16,

    /// delay timer, counts down at 60Hz once set
    delay_timer: u8,

    /// sound timer, counts down at 60Hz once set
    sound_timer: u8,

    /// return-address stack for gosub instructions
    stack: Vec<u16>,

    /// all of memory.  fonts are stored at 0x50-0x9f, and programs begin at 0x200
    mem: Vec<u8>,

    /// true if the emulator should run at 1khz, false for full speed
    slow: bool,

    /// SDL handle
    sdl: Sdl,

    /// SDL canvas
    canvas: Canvas<Window>,

    /// SDL audio device
    audio: AudioDevice<T>,

    /// video memory: 64x32 monochrome pixels
    vmem: [[bool; 64]; 32],

    /// true if vmem has been changed since the last draw
    vmem_dirty: bool,

    /// real-world time when delay_timer will next decrement
    next_tick: SystemTime,

    /// true for all keys currently held down
    keys_pressed: [bool; 16],

    /// Are we blocked waiting for a display interrupt or keyboard input?
    blocked: Blocking,
}

impl<T: AudioCallback> Emulator<T> {
    fn new(
        sdl: Sdl,
        canvas: Canvas<Window>,
        audio: AudioDevice<T>,
        slow: bool,
        mem: Vec<u8>,
    ) -> Self {
        let mut mem = mem;
        if mem.len() < 4096 {
            mem.append(&mut vec![0; 4096 - mem.len()]);
        }
        Self {
            sdl,
            canvas,
            audio,
            pc: 0x200,
            v: [0; 16],
            i: 0,
            delay_timer: 0,
            sound_timer: 0,
            stack: Vec::new(),
            slow,
            mem,
            vmem: [[false; 64]; 32],
            vmem_dirty: false,
            next_tick: std::time::SystemTime::now(),
            keys_pressed: [false; 16],
            blocked: Blocking::None,
        }
    }

    fn parse_keycode(keycode: Option<Keycode>) -> Option<u8> {
        if let Some(c) = keycode {
            if c.name().len() == 1 {
                return u8::from_str_radix(&c.name(), 16).ok();
            }
        }
        None
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Quit { .. } => exit(0),
            Event::KeyDown { keycode, .. } => {
                if let Some(n) = Self::parse_keycode(keycode) {
                    self.keys_pressed[n as usize] = true;
                    if self.blocked == Blocking::WaitForKey {
                        self.blocked = Blocking::KeyPressed(n);
                    }
                }
            }
            Event::KeyUp { keycode, .. } => {
                if let Some(n) = Self::parse_keycode(keycode) {
                    self.keys_pressed[n as usize] = false;
                    if self.blocked == Blocking::KeyPressed(n) {
                        self.blocked = Blocking::KeyReleased(n);
                    }
                }
                if let Some(kc) = keycode {
                    if kc.name() == "S" {
                        self.slow = !self.slow;
                    }
                }
            }
            _ => {}
        }
    }

    fn run(&mut self) {
        while self.blocked.blocked_for_key() {
            self.show_vmem();
            self.handle_event(self.sdl.event_pump().unwrap().wait_event());
        }
        if self.blocked.blocked_for_frame() {
            if let Ok(wait) = self.next_tick.duration_since(SystemTime::now()) {
                self.show_vmem();
                sleep(wait);
            }
        }

        while (self.delay_timer > 0 || self.sound_timer > 0) && SystemTime::now() >= self.next_tick {
            if self.delay_timer > 0 {
                self.delay_timer -= 1;
            }
            if self.sound_timer > 0 {
                self.sound_timer -= 1;
                if self.sound_timer == 0 {
                    self.audio.pause();
                }
            }
            self.next_tick += TICK;
            if self.blocked.blocked_for_frame() {
                self.blocked = Blocking::None;
            }
        }
        for event in self.sdl.event_pump().unwrap().poll_iter() {
            self.handle_event(event);
        }
        let instruction =
            ((self.mem[self.pc as usize] as u16) << 8) | self.mem[self.pc as usize + 1] as u16;
        // println!("pc={:03X} op={:04X}", self.pc, instruction);
        decode::decode(instruction, self);
        self.show_vmem();
        if self.slow {
            sleep(Duration::from_millis(1));
        }
    }

    fn show_vmem(&mut self) {
        if !self.vmem_dirty {
            return;
        }
        self.vmem_dirty = false;
        self.canvas.set_draw_color(Color::RGB(16, 18, 20));
        self.canvas.clear();

        let (w, h) = self.canvas.window().drawable_size();
        let (scalex, scaley) = (w / 64, h / 32);
        for row in 0..32 {
            for col in 0..64 {
                if self.vmem[row as usize][col as usize] {
                    self.canvas.set_draw_color(Color::GREY);
                    let rect = Rect::new(
                        (col * scalex) as i32 + 1,
                        (row * scaley) as i32 + 1,
                        scalex - 2,
                        scaley - 2,
                    );
                    self.canvas.fill_rect(rect).expect("draw_rect");
                }
            }
        }
        self.canvas.present();
    }
}

impl<T: AudioCallback> Consumer for Emulator<T> {
    fn call(&mut self, addr: u16) {
        panic!("call 0x{addr:04X}");
    }

    fn disp_clear(&mut self) {
        for row in 0..32 {
            for col in 0..64 {
                self.vmem[row][col] = false;
            }
        }
        self.vmem_dirty = true;
        self.pc += 2;
    }

    fn do_return(&mut self) {
        self.pc = self.stack.pop().unwrap();
    }

    fn do_goto(&mut self, addr: u16) {
        // Sleep forever on trivial infinite loops, i.e., self-jumps
        if self.pc == addr {
            self.blocked = Blocking::Halt;
        }
        self.pc = addr;
    }

    fn do_gosub(&mut self, addr: u16) {
        self.stack.push(self.pc + 2);
        self.pc = addr;
    }

    fn skip_if_eq_imm(&mut self, reg: u8, val: u8) {
        if self.v[reg as usize] == val {
            self.pc += 4;
        } else {
            self.pc += 2;
        }
    }

    fn skip_if_ne_imm(&mut self, reg: u8, val: u8) {
        if self.v[reg as usize] != val {
            self.pc += 4;
        } else {
            self.pc += 2;
        }
    }

    fn skip_if_eq(&mut self, r1: u8, r2: u8) {
        if self.v[r1 as usize] == self.v[r2 as usize] {
            self.pc += 4;
        } else {
            self.pc += 2;
        }
    }

    fn set_imm(&mut self, reg: u8, val: u8) {
        self.v[reg as usize] = val;
        self.pc += 2;
    }

    fn add_imm(&mut self, reg: u8, val: u8) {
        self.v[reg as usize] = self.v[reg as usize].wrapping_add(val);
        self.pc += 2;
    }

    fn assign(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] = self.v[r2 as usize];
        self.pc += 2;
    }

    fn or(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] |= self.v[r2 as usize];
        if r1 != 0xf {
            self.v[0xf] = 0;
        }
        self.pc += 2;
    }

    fn and(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] &= self.v[r2 as usize];
        if r1 != 0xf {
            self.v[0xf] = 0;
        }
        self.pc += 2;
    }

    fn xor(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] ^= self.v[r2 as usize];
        if r1 != 0xf {
            self.v[0xf] = 0;
        }
        self.pc += 2;
    }

    fn add(&mut self, r1: u8, r2: u8) {
        let sum = self.v[r1 as usize] as u16 + self.v[r2 as usize] as u16;
        self.v[r1 as usize] = sum as u8;
        self.v[0xf] = if sum > 0xff { 1 } else { 0 };
        self.pc += 2;
    }

    fn sub(&mut self, r1: u8, r2: u8) {
        let diff = self.v[r1 as usize] as i16 - self.v[r2 as usize] as i16;
        self.v[r1 as usize] = diff as u8;
        self.v[0xf] = if diff < 0 { 0 } else { 1 };
        self.pc += 2;
    }

    fn shr1(&mut self, r1: u8, r2: u8) {
        let spilled = self.v[r2 as usize] & 1;
        self.v[r1 as usize] = self.v[r2 as usize] >> 1;
        self.v[0xf] = spilled;
        self.pc += 2;
    }

    fn sub2(&mut self, r1: u8, r2: u8) {
        let diff = self.v[r2 as usize] as i16 - self.v[r1 as usize] as i16;
        self.v[r1 as usize] = diff as u8;
        self.v[0xf] = if diff < 0 { 0 } else { 1 };
        self.pc += 2;
    }

    fn shl1(&mut self, r1: u8, r2: u8) {
        let spilled = (self.v[r2 as usize] & 0x80) >> 7;
        self.v[r1 as usize] = self.v[r2 as usize] << 1;
        self.v[0xf] = spilled;
        self.pc += 2;
    }

    fn skip_if_ne(&mut self, r1: u8, r2: u8) {
        if self.v[r1 as usize] != self.v[r2 as usize] {
            self.pc += 4;
        } else {
            self.pc += 2;
        }
    }

    fn seti(&mut self, addr: u16) {
        self.i = addr;
        self.pc += 2;
    }

    fn jmpv0plus(&mut self, addr: u16) {
        self.pc = self.v[0] as u16 + addr;
    }

    fn rand(&mut self, reg: u8, imm: u8) {
        self.v[reg as usize] = rand::random::<u8>() & imm;
        self.pc += 2;
    }

    fn draw(&mut self, r1: u8, r2: u8, height: u8) {
        self.v[0xf] = 0;
        let bx = self.v[r1 as usize] as usize % 64;
        let by = self.v[r2 as usize] as usize % 32;
        for row in 0..height as usize {
            let y = by + row;
            if y >= 32 {
                continue;
            }
            let bits = self.mem[(self.i + row as u16) as usize];
            for col in 0..8 {
                let x = bx + col;
                if x >= 64 {
                    continue;
                }
                let flipbit = (bits >> (7 - col)) & 1 != 0;
                if flipbit {
                    if self.vmem[by + row][bx + col] {
                        self.v[0xf] = 1;
                    }
                    self.vmem[by + row][bx + col] ^= flipbit;
                }
            }
        }
        self.vmem_dirty = true;
        self.blocked = Blocking::WaitForFrame;
        self.pc += 2;
    }

    fn skip_if_key(&mut self, reg: u8) {
        let key = self.v[reg as usize] & 0xf;
        if self.keys_pressed[key as usize] {
            self.pc += 4;
        } else {
            self.pc += 2;
        }
    }

    fn skip_if_not_key(&mut self, reg: u8) {
        let key = self.v[reg as usize] & 0xf;
        if self.keys_pressed[key as usize] {
            self.pc += 2;
        } else {
            self.pc += 4;
        }
    }

    fn get_delay(&mut self, reg: u8) {
        self.v[reg as usize] = self.delay_timer;
        if self.delay_timer > 0 {
            self.blocked = Blocking::WaitForFrame;
        }
        self.pc += 2;
    }

    fn get_key(&mut self, reg: u8) {
        if let Blocking::KeyReleased(n) = self.blocked {
            self.pc += 2;
            self.v[reg as usize] = n as u8;
            self.blocked = Blocking::None;
        } else {
            self.blocked = Blocking::WaitForKey;
        }
    }

    fn delay_timer(&mut self, reg: u8) {
        let start_timers = self.delay_timer == 0 && self.sound_timer == 0;
        self.delay_timer = self.v[reg as usize];
        if start_timers && self.delay_timer > 0 {
            self.next_tick = SystemTime::now() + TICK;
        }
        self.pc += 2;
    }

    fn sound_timer(&mut self, reg: u8) {
        let start_timers = self.delay_timer == 0 && self.sound_timer == 0;
        self.sound_timer = self.v[reg as usize];
        if start_timers && self.sound_timer > 0 {
            self.audio.resume();
        } else if self.sound_timer == 0 {
            self.audio.pause();
        }
        self.pc += 2;
    }

    fn addi(&mut self, reg: u8) {
        self.i += self.v[reg as usize] as u16;
        self.pc += 2;
    }

    fn seti_sprite(&mut self, reg: u8) {
        self.i = 0x50 + 5 * self.v[(reg & 0xf) as usize] as u16;
        self.pc += 2;
    }

    fn set_bcd(&mut self, reg: u8) {
        let val = self.v[reg as usize];
        self.mem[self.i as usize + 0] = val / 100;
        self.mem[self.i as usize + 1] = (val / 10) % 10;
        self.mem[self.i as usize + 2] = val % 10;
        self.pc += 2;
    }

    fn reg_dump(&mut self, reg: u8) {
        for i in 0..=reg {
            self.mem[self.i as usize] = self.v[i as usize];
            self.i += 1;
        }
        self.pc += 2;
    }

    fn reg_load(&mut self, reg: u8) {
        for i in 0..=reg {
            self.v[i as usize] = self.mem[self.i as usize];
            self.i += 1;
        }
        self.pc += 2;
    }

    fn undefined(&mut self, instruction: u16) {
        panic!("undefined: 0x{instruction:04X}");
    }
}

const FONT: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

const TICK: Duration = Duration::from_micros(1000000 / 60);

fn main() {
    let mut filename: Option<String> = None;
    let mut slow = false;
    for arg in std::env::args() {
        match arg.as_str() {
            "--slow" => slow = true,
            _ => filename = Some(arg),
        }
    }
    let mut fp = std::fs::File::open(filename.expect("filename")).expect("open");
    let mut buf: Vec<u8> = Vec::new();
    buf.append(&mut vec![0; 0x50]);
    buf.append(&mut Vec::from(&FONT));
    buf.append(&mut vec![0; 512 - 0x50 - 0x50]);
    fp.read_to_end(&mut buf).expect("read");

    let sdl = sdl2::init().unwrap();
    let canvas = init_video(&sdl);
    let audio = init_audio(&sdl);

    let mut emu = Emulator::new(sdl, canvas, audio, slow, buf);
    loop {
        emu.run();
    }
}

fn init_video(sdl: &Sdl) -> Canvas<Window> {
    let video = sdl.video().unwrap();
    let dm = video.desktop_display_mode(0).unwrap();

    // Make a window 1/4 of the screen, rounded up to the nearest 64x32
    let w = (dm.w / 2 + 63) >> 6 << 6;
    let h = (dm.h / 2 + 31) >> 5 << 5;

    video
        .window("CHIP-8", w as u32, h as u32)
        .build()
        .unwrap()
        .into_canvas()
        .build()
        .unwrap()
}

fn init_audio(sdl: &Sdl) -> AudioDevice<SquareWave> {
    let audio = sdl.audio().unwrap();

    let desired_spec = AudioSpecDesired {
        freq: Some(44100),
        channels: Some(1), // mono
        samples: None,     // default sample size
    };

    let device = audio
        .open_playback(None, &desired_spec, |spec| {
            // initialize the audio callback
            SquareWave {
                phase_inc: 500.0 / spec.freq as f32,
                phase: 0.0,
                volume: 0.25,
            }
        })
        .unwrap();

    device
}

struct SquareWave {
    phase_inc: f32,
    phase: f32,
    volume: f32,
}

impl AudioCallback for SquareWave {
    type Channel = f32;

    fn callback(&mut self, out: &mut [f32]) {
        // Generate a square wave
        for x in out.iter_mut() {
            *x = if self.phase <= 0.5 {
                self.volume
            } else {
                -self.volume
            };
            self.phase = (self.phase + self.phase_inc) % 1.0;
        }
    }
}
