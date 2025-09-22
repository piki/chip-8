use std::io::Read;

use chip_8::decode::{self, Consumer};

struct Disassembler {}

impl Consumer for Disassembler {
    fn call(&mut self, addr: u16) {
        println!("call 0x{addr:04X}");
    }

    fn disp_clear(&mut self) {
        println!("disp_clear");
    }

    fn do_return(&mut self) {
        println!("return");
    }

    fn do_goto(&mut self, addr: u16) {
        println!("goto 0x{addr:04X}");
    }

    fn do_gosub(&mut self, addr: u16) {
        println!("gosub 0x{addr:04X}");
    }

    fn skip_if_eq_imm(&mut self, reg: u8, val: u8) {
        println!("skip_if V{reg:X} == 0x{val:02X}");
    }

    fn skip_if_ne_imm(&mut self, reg: u8, val: u8) {
        println!("skip_if V{reg:X} != 0x{val:02X}");
    }

    fn skip_if_eq(&mut self, r1: u8, r2: u8) {
        println!("skip_if V{r1:X} == V{r2:X}");
    }

    fn set_imm(&mut self, reg: u8, val: u8) {
        println!("V{reg:X} := 0x{val:02X}");
    }

    fn add_imm(&mut self, reg: u8, val: u8) {
        println!("V{reg:X} += 0x{val:02X}");
    }

    fn assign(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} := V{r2:X}");
    }

    fn or(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} |= V{r2:X}");
    }

    fn and(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} &= V{r2:X}");
    }

    fn xor(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} ^= V{r2:X}");
    }

    fn add(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} += V{r2:X}");
    }

    fn sub(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} -= V{r2:X}");
    }

    fn shr1(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} = V{r2:X} >> 1");
    }

    fn sub2(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} := V{r2:X} - V{r1:X}");
    }

    fn shl1(&mut self, r1: u8, r2: u8) {
        println!("V{r1:X} = V{r2:X} << 1");
    }

    fn skip_if_ne(&mut self, r1: u8, r2: u8) {
        println!("skip_if V{r1:X} != V{r2:X}");
    }

    fn seti(&mut self, addr: u16) {
        println!("I := 0x{addr:03X}");
    }

    fn jmpv0plus(&mut self, addr: u16) {
        println!("JMP V0 + 0x{addr:03X}");
    }

    fn rand(&mut self, reg: u8, imm: u8) {
        println!("V{reg:X} = rand() & 0x{imm:2X}");
    }

    fn draw(&mut self, r1: u8, r2: u8, height: u8) {
        println!("draw(V{r1:X}, V{r2:X}, {height})");
    }

    fn skip_if_key(&mut self, reg: u8) {
        println!("skip_if_key V{reg:X}");
    }

    fn skip_if_not_key(&mut self, reg: u8) {
        println!("skip_if_not_key V{reg:X}");
    }

    fn get_delay(&mut self, reg: u8) {
        println!("V{reg:X} := get_delay()");
    }

    fn get_key(&mut self, reg: u8) {
        println!("V{reg:X} := get_key()");
    }

    fn delay_timer(&mut self, reg: u8) {
        println!("delay_timer := V{reg:X}");
    }

    fn sound_timer(&mut self, reg: u8) {
        println!("sound_timer := V{reg:X}");
    }

    fn addi(&mut self, reg: u8) {
        println!("I += V{reg:X}");
    }

    fn seti_sprite(&mut self, reg: u8) {
        println!("I := sprite_addr[V{reg:X}]");
    }

    fn set_bcd(&mut self, reg: u8) {
        println!("set_bcd({reg:X})");
    }

    fn reg_dump(&mut self, reg: u8) {
        println!("reg_dump({reg:X})");
    }

    fn reg_load(&mut self, reg: u8) {
        println!("reg_load({reg:X})");
    }

    fn undefined(&mut self, instruction: u16) {
        println!("undefined: 0x{instruction:04X}");
    }
}

fn main() {
    let mut d = Disassembler {};
    let filename = std::env::args().nth(1).expect("argv[1]");
    let mut fp = std::fs::File::open(filename).expect("open");
    let mut buf: Vec<u8> = Vec::new();
    buf.append(&mut vec![0; 512]);
    fp.read_to_end(&mut buf).expect("read");
    println!("{} bytes read", buf.len());
    for addr in (512..buf.len() & !1).step_by(2) {
        let instruction = ((buf[addr] as u16) << 8) | buf[addr + 1] as u16;
        print!("{addr:04X} [{instruction:04X}] ");
        decode::decode(instruction, &mut d);
    }
}
