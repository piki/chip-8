use std::{io::{stdout, Read, Write}, process::exit};

use chip_8::decode::{self, Consumer};

struct Emulator {
    pc: u16,
    v: [u8; 16],
    i: u16,
    delay_timer: u8,
    sound_timer: u8,
    stack: Vec<u16>,
    mem: Vec<u8>,
    vmem: [[bool; 64]; 32],
}

impl Emulator {
    fn new(mem: Vec<u8>) -> Self {
        let mut mem = mem;
        if mem.len() < 4096 {
            mem.append(&mut vec![0; 4096 - mem.len()]);
        }
        Self {
            pc: 0x200,
            v: [0; 16],
            i: 0,
            delay_timer: 0,
            sound_timer: 0,
            stack: Vec::new(),
            mem,
            vmem: [[false; 64]; 32],
        }
    }

    fn run(&mut self) {
        let instruction = ((self.mem[self.pc as usize] as u16) << 8) | self.mem[self.pc as usize + 1] as u16;
        // println!("pc={:03X} op={:04X}", self.pc, instruction);
        decode::decode(instruction, self);
    }
}

impl Consumer for Emulator {
    fn call(&mut self, addr: u16) {
        panic!("call 0x{addr:04X}");
    }

    fn disp_clear(&mut self) {
        print!("\x1b[2J");
        stdout().flush().unwrap();
        for row in 0..32 {
            for col in 0..64 {
                self.vmem[row][col] = false;
            }
        }
        self.pc += 2;
    }

    fn do_return(&mut self) {
        self.pc = self.stack.pop().unwrap();
    }

    fn do_goto(&mut self, addr: u16) {
        // Quit on trivial infinite loops, i.e., self-jumps
        if self.pc == addr {
            exit(0);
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
        self.pc += 2;
    }

    fn and(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] &= self.v[r2 as usize];
        self.pc += 2;
    }

    fn xor(&mut self, r1: u8, r2: u8) {
        self.v[r1 as usize] ^= self.v[r2 as usize];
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

    fn shr1(&mut self, reg: u8) {
        self.v[0xf] = self.v[reg as usize] & 1;
        self.v[reg as usize] >>= 1;
        self.pc += 2;
    }

    fn sub2(&mut self, r1: u8, r2: u8) {
        let diff = self.v[r2 as usize] as i16 - self.v[r1 as usize] as i16;
        self.v[r1 as usize] = diff as u8;
        self.v[0xf] = if diff < 0 { 0 } else { 1 };
        self.pc += 2;
    }

    fn shl1(&mut self, reg: u8) {
        self.v[0xf] = (self.v[reg as usize] & 0x80) >> 7;
        self.v[reg as usize] <<= 1;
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
        let bx = self.v[r1 as usize] as usize;
        let by = self.v[r2 as usize] as usize;
        for row in 0..height as usize {
            let y = by + row;
            if y >= 32 { continue; }
            let bits = self.mem[(self.i + row as u16) as usize];
            for col in 0..8 {
                let x = bx + col;
                if x >= 64 { continue; }
                let setbit = (bits >> (7-col)) & 1 != 0;
                if !setbit && self.vmem[by+row][bx+col] {
                    self.v[0xf] = 1;
                }
                self.vmem[by+row][bx+col] = setbit;
            }
        }

        print!("\x1b[2J\x1b[H");
        for row in (0..32).step_by(2) {
            for col in 0..64 {
                match (self.vmem[row][col], self.vmem[row+1][col]) {
                    (true, true) => print!("█"),
                    (true, false) => print!("▀"),
                    (false, true) => print!("▄"),
                    (false, false) => print!(" "),
                }
            }
            println!();
        }
        self.pc += 2;
    }

    fn skip_if_key(&mut self, reg: u8) {
        println!("skip_if_key V{reg:X}");
        self.pc += 2; // WRITEME: assume no key
    }

    fn skip_if_not_key(&mut self, reg: u8) {
        println!("skip_if_not_key V{reg:X}");
        self.pc += 4; // WRITEME: assume no key
    }

    fn get_delay(&mut self, reg: u8) {
        self.v[reg as usize] = self.delay_timer;
        self.pc += 2;
    }

    fn get_key(&mut self, reg: u8) {
        println!("V{reg:X} := get_key()");
        self.v[reg as usize] = 1;  // WRITEME: wait for a real key
        self.pc += 2;
    }

    fn delay_timer(&mut self, reg: u8) {
        self.delay_timer = self.v[reg as usize];
        // WRITEME: count down the delay timer
        self.pc += 2;
    }

    fn sound_timer(&mut self, reg: u8) {
        self.sound_timer = self.v[reg as usize];
        // WRITEME: count down the sound timer and play sounds
        self.pc += 2;
    }

    fn addi(&mut self, reg: u8) {
        self.i += self.v[reg as usize] as u16;
        self.pc += 2;
    }

    fn seti_sprite(&mut self, reg: u8) {
        self.i = 0x50 + 5 * self.v[reg as usize] as u16;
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
            self.mem[(self.i + i as u16) as usize] = self.v[i as usize];
        }
        self.pc += 2;
    }

    fn reg_load(&mut self, reg: u8) {
        for i in 0..=reg {
            self.v[i as usize] = self.mem[(self.i + i as u16) as usize];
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
    0xF0, 0x80, 0xF0, 0x80, 0x80  // F
];

fn main() {
    let filename = std::env::args().nth(1).expect("argv[1]");
    let mut fp = std::fs::File::open(filename).expect("open");
    let mut buf: Vec<u8> = Vec::new();
    buf.append(&mut vec![0; 0x50]);
    buf.append(&mut Vec::from(&FONT));
    buf.append(&mut vec![0; 512-0x50-0x50]);
    fp.read_to_end(&mut buf).expect("read");
    println!("{} bytes read", buf.len());
    let mut emu = Emulator::new(buf);
    loop {
        emu.run();
    }
}
