pub trait Consumer {
    fn call(&mut self, addr: u16);
    fn disp_clear(&mut self);
    fn do_return(&mut self);
    fn do_goto(&mut self, addr: u16);
    fn do_gosub(&mut self, addr: u16);
    fn skip_if_eq_imm(&mut self, reg: u8, val: u8);
    fn skip_if_ne_imm(&mut self, reg: u8, val: u8);
    fn skip_if_eq(&mut self, r1: u8, r2: u8);
    fn set_imm(&mut self, reg: u8, val: u8);
    fn add_imm(&mut self, reg: u8, val: u8);
    fn assign(&mut self, r1: u8, r2: u8);
    fn or(&mut self, r1: u8, r2: u8);
    fn and(&mut self, r1: u8, r2: u8);
    fn xor(&mut self, r1: u8, r2: u8);
    fn add(&mut self, r1: u8, r2: u8);
    fn sub(&mut self, r1: u8, r2: u8);
    fn shr1(&mut self, r1: u8, r2: u8);
    fn sub2(&mut self, r1: u8, r2: u8);
    fn shl1(&mut self, r1: u8, r2: u8);
    fn skip_if_ne(&mut self, r1: u8, r2: u8);
    fn seti(&mut self, addr: u16);
    fn jmpv0plus(&mut self, addr: u16);
    fn rand(&mut self, reg: u8, imm: u8);
    fn draw(&mut self, r1: u8, r2: u8, ht: u8);
    fn skip_if_key(&mut self, reg: u8);
    fn skip_if_not_key(&mut self, reg: u8);
    fn get_delay(&mut self, reg: u8);
    fn get_key(&mut self, reg: u8);
    fn delay_timer(&mut self, reg: u8);
    fn sound_timer(&mut self, reg: u8);
    fn addi(&mut self, reg: u8);
    fn seti_sprite(&mut self, reg: u8);
    fn set_bcd(&mut self, reg: u8);
    fn reg_dump(&mut self, reg: u8);
    fn reg_load(&mut self, reg: u8);
    fn undefined(&mut self, instruction: u16);
}

pub fn decode<T: Consumer>(instruction: u16, consumer: &mut T) {
    let r1 = ((instruction & 0xf00) >> 8) as u8;
    let r2 = ((instruction & 0x0f0) >> 4) as u8;
    let imm = (instruction & 0xff) as u8;
    let addr = instruction & 0xfff;

    match instruction & 0xf000 {
        0x0000 => match addr {
            0x0e0 => consumer.disp_clear(),
            0x0ee => consumer.do_return(),
            _ => consumer.call(addr),
        },
        0x1000 => consumer.do_goto(addr),
        0x2000 => consumer.do_gosub(addr),
        0x3000 => consumer.skip_if_eq_imm(r1, imm),
        0x4000 => consumer.skip_if_ne_imm(r1, imm),
        0x5000 if instruction & 0xf == 0 => consumer.skip_if_eq(r1, r2),
        0x6000 => consumer.set_imm(r1, imm),
        0x7000 => consumer.add_imm(r1, imm),
        0x8000 => match instruction & 0xf {
            0x0 => consumer.assign(r1, r2),
            0x1 => consumer.or(r1, r2),
            0x2 => consumer.and(r1, r2),
            0x3 => consumer.xor(r1, r2),
            0x4 => consumer.add(r1, r2),
            0x5 => consumer.sub(r1, r2),
            0x6 => consumer.shr1(r1, r2),
            0x7 => consumer.sub2(r1, r2),
            0xe => consumer.shl1(r1, r2),
            _ => consumer.undefined(instruction),
        },
        0x9000 if instruction & 0xf == 0 => consumer.skip_if_ne(r1, r2),
        0xa000 => consumer.seti(addr),
        0xb000 => consumer.jmpv0plus(addr),
        0xc000 => consumer.rand(r1, imm),
        0xd000 => consumer.draw(r1, r2, imm & 0xf),
        0xe000 => match imm {
            0x9e => consumer.skip_if_key(r1),
            0xa1 => consumer.skip_if_not_key(r1),
            _ => consumer.undefined(instruction),
        },
        0xf000 => match imm {
            0x07 => consumer.get_delay(r1),
            0x0a => consumer.get_key(r1),
            0x15 => consumer.delay_timer(r1),
            0x18 => consumer.sound_timer(r1),
            0x1e => consumer.addi(r1),
            0x29 => consumer.seti_sprite(r1),
            0x33 => consumer.set_bcd(r1),
            0x55 => consumer.reg_dump(r1),
            0x65 => consumer.reg_load(r1),
            _ => consumer.undefined(instruction),
        },
        _ => consumer.undefined(instruction),
    };
}
