//! A small MOS 6502 core (the 2A03's CPU: no decimal mode), enough to run
//! a sound driver. Official opcodes only; cycle counts are not modelled
//! because the driver runs to completion once per video frame.

/// Memory seen by the CPU.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, value: u8);
}

const C: u8 = 0x01;
const Z: u8 = 0x02;
const I: u8 = 0x04;
const D: u8 = 0x08;
const B: u8 = 0x10;
const U: u8 = 0x20;
const V: u8 = 0x40;
const N: u8 = 0x80;

/// Why a subroutine call stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError {
    /// An opcode this core does not implement (unofficial or KIL).
    IllegalOpcode { pc: u16, opcode: u8 },
    /// The routine did not return within the step budget.
    Timeout,
}

#[derive(Debug, Clone, Default)]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
}

/// Return address used by [`Cpu::call`]: execution stops when the routine
/// returns here. It lies in unmapped space ($5000) on the NES.
const RETURN_SENTINEL: u16 = 0x5000;

#[derive(Clone, Copy)]
enum Mode {
    Imp,
    Acc,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    Izx,
    Izy,
    Ind,
    Rel,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu {
            s: 0xFD,
            p: I | U,
            ..Cpu::default()
        }
    }

    /// Call the subroutine at `addr` (like `JSR addr`) and run until it
    /// returns, executing at most `max_steps` instructions.
    pub fn call(&mut self, bus: &mut dyn Bus, addr: u16, max_steps: u32) -> Result<u32, CallError> {
        let ret = RETURN_SENTINEL.wrapping_sub(1);
        self.push(bus, (ret >> 8) as u8);
        self.push(bus, ret as u8);
        self.pc = addr;
        for n in 0..max_steps {
            if self.pc == RETURN_SENTINEL {
                return Ok(n);
            }
            self.step(bus)?;
        }
        Err(CallError::Timeout)
    }

    fn push(&mut self, bus: &mut dyn Bus, v: u8) {
        bus.write(0x0100 | self.s as u16, v);
        self.s = self.s.wrapping_sub(1);
    }

    fn pull(&mut self, bus: &mut dyn Bus) -> u8 {
        self.s = self.s.wrapping_add(1);
        bus.read(0x0100 | self.s as u16)
    }

    fn fetch(&mut self, bus: &mut dyn Bus) -> u8 {
        let v = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn fetch16(&mut self, bus: &mut dyn Bus) -> u16 {
        let lo = self.fetch(bus) as u16;
        let hi = self.fetch(bus) as u16;
        lo | (hi << 8)
    }

    fn zp16(bus: &mut dyn Bus, zp: u8) -> u16 {
        let lo = bus.read(zp as u16) as u16;
        let hi = bus.read(zp.wrapping_add(1) as u16) as u16;
        lo | (hi << 8)
    }

    /// Effective address for a memory operand.
    fn addr(&mut self, bus: &mut dyn Bus, mode: Mode) -> u16 {
        match mode {
            Mode::Imm => {
                let a = self.pc;
                self.pc = self.pc.wrapping_add(1);
                a
            }
            Mode::Zp => self.fetch(bus) as u16,
            Mode::Zpx => self.fetch(bus).wrapping_add(self.x) as u16,
            Mode::Zpy => self.fetch(bus).wrapping_add(self.y) as u16,
            Mode::Abs => self.fetch16(bus),
            Mode::Abx => self.fetch16(bus).wrapping_add(self.x as u16),
            Mode::Aby => self.fetch16(bus).wrapping_add(self.y as u16),
            Mode::Izx => {
                let zp = self.fetch(bus).wrapping_add(self.x);
                Self::zp16(bus, zp)
            }
            Mode::Izy => {
                let zp = self.fetch(bus);
                Self::zp16(bus, zp).wrapping_add(self.y as u16)
            }
            Mode::Ind => {
                // The 6502 page-wrap bug: ($xxFF) reads the high byte from $xx00.
                let p = self.fetch16(bus);
                let lo = bus.read(p) as u16;
                let hi = bus.read((p & 0xFF00) | (p.wrapping_add(1) & 0x00FF)) as u16;
                lo | (hi << 8)
            }
            Mode::Imp | Mode::Acc | Mode::Rel => unreachable!("no address for this mode"),
        }
    }

    fn nz(&mut self, v: u8) -> u8 {
        self.p &= !(N | Z);
        if v == 0 {
            self.p |= Z;
        }
        self.p |= v & N;
        v
    }

    fn set(&mut self, flag: u8, on: bool) {
        if on {
            self.p |= flag;
        } else {
            self.p &= !flag;
        }
    }

    fn adc(&mut self, v: u8) {
        let sum = self.a as u16 + v as u16 + (self.p & C) as u16;
        let r = sum as u8;
        self.set(C, sum > 0xFF);
        self.set(V, (!(self.a ^ v) & (self.a ^ r) & 0x80) != 0);
        self.a = self.nz(r);
    }

    fn cmp(&mut self, reg: u8, v: u8) {
        self.set(C, reg >= v);
        self.nz(reg.wrapping_sub(v));
    }

    fn branch(&mut self, bus: &mut dyn Bus, cond: bool) {
        let off = self.fetch(bus) as i8;
        if cond {
            self.pc = self.pc.wrapping_add(off as i16 as u16);
        }
    }

    /// Read-modify-write helper for shifts, rotates, INC and DEC.
    fn rmw(&mut self, bus: &mut dyn Bus, mode: Mode, f: fn(&mut Cpu, u8) -> u8) {
        if let Mode::Acc = mode {
            let a = self.a;
            self.a = f(self, a);
        } else {
            let addr = self.addr(bus, mode);
            let v = bus.read(addr);
            let r = f(self, v);
            bus.write(addr, r);
        }
    }

    fn asl(&mut self, v: u8) -> u8 {
        self.set(C, v & 0x80 != 0);
        self.nz(v << 1)
    }
    fn lsr(&mut self, v: u8) -> u8 {
        self.set(C, v & 1 != 0);
        self.nz(v >> 1)
    }
    fn rol(&mut self, v: u8) -> u8 {
        let c = self.p & C;
        self.set(C, v & 0x80 != 0);
        self.nz((v << 1) | c)
    }
    fn ror(&mut self, v: u8) -> u8 {
        let c = (self.p & C) << 7;
        self.set(C, v & 1 != 0);
        self.nz((v >> 1) | c)
    }
    fn inc(&mut self, v: u8) -> u8 {
        self.nz(v.wrapping_add(1))
    }
    fn dec(&mut self, v: u8) -> u8 {
        self.nz(v.wrapping_sub(1))
    }

    /// Execute one instruction.
    pub fn step(&mut self, bus: &mut dyn Bus) -> Result<(), CallError> {
        use Mode::*;
        let pc = self.pc;
        let op = self.fetch(bus);
        // Group the opcode into (operation, addressing mode).
        let mode = match op {
            0x00 | 0x08 | 0x18 | 0x28 | 0x38 | 0x40 | 0x48 | 0x58 | 0x60 | 0x68 | 0x78 | 0x88
            | 0x8A | 0x98 | 0x9A | 0xA8 | 0xAA | 0xB8 | 0xBA | 0xC8 | 0xCA | 0xD8 | 0xE8 | 0xEA
            | 0xF8 => Imp,
            0x0A | 0x2A | 0x4A | 0x6A => Acc,
            0x09 | 0x29 | 0x49 | 0x69 | 0xA0 | 0xA2 | 0xA9 | 0xC0 | 0xC9 | 0xE0 | 0xE9 => Imm,
            0x05 | 0x06 | 0x24 | 0x25 | 0x26 | 0x45 | 0x46 | 0x65 | 0x66 | 0x84 | 0x85 | 0x86
            | 0xA4 | 0xA5 | 0xA6 | 0xC4 | 0xC5 | 0xC6 | 0xE4 | 0xE5 | 0xE6 => Zp,
            0x15 | 0x16 | 0x35 | 0x36 | 0x55 | 0x56 | 0x75 | 0x76 | 0x94 | 0x95 | 0xB4 | 0xB5
            | 0xD5 | 0xD6 | 0xF5 | 0xF6 => Zpx,
            0x96 | 0xB6 => Zpy,
            0x0D | 0x0E | 0x20 | 0x2C | 0x2D | 0x2E | 0x4C | 0x4D | 0x4E | 0x6D | 0x6E | 0x8C
            | 0x8D | 0x8E | 0xAC | 0xAD | 0xAE | 0xCC | 0xCD | 0xCE | 0xEC | 0xED | 0xEE => Abs,
            0x1D | 0x1E | 0x3D | 0x3E | 0x5D | 0x5E | 0x7D | 0x7E | 0x9D | 0xBC | 0xBD | 0xDD
            | 0xDE | 0xFD | 0xFE => Abx,
            0x19 | 0x39 | 0x59 | 0x79 | 0x99 | 0xB9 | 0xBE | 0xD9 | 0xF9 => Aby,
            0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xA1 | 0xC1 | 0xE1 => Izx,
            0x11 | 0x31 | 0x51 | 0x71 | 0x91 | 0xB1 | 0xD1 | 0xF1 => Izy,
            0x6C => Ind,
            0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xB0 | 0xD0 | 0xF0 => Rel,
            _ => return Err(CallError::IllegalOpcode { pc, opcode: op }),
        };
        macro_rules! load {
            () => {{
                let a = self.addr(bus, mode);
                bus.read(a)
            }};
        }
        match op {
            // Loads and stores
            0xA9 | 0xA5 | 0xB5 | 0xAD | 0xBD | 0xB9 | 0xA1 | 0xB1 => {
                let v = load!();
                self.a = self.nz(v)
            }
            0xA2 | 0xA6 | 0xB6 | 0xAE | 0xBE => {
                let v = load!();
                self.x = self.nz(v)
            }
            0xA0 | 0xA4 | 0xB4 | 0xAC | 0xBC => {
                let v = load!();
                self.y = self.nz(v)
            }
            0x85 | 0x95 | 0x8D | 0x9D | 0x99 | 0x81 | 0x91 => {
                let a = self.addr(bus, mode);
                bus.write(a, self.a)
            }
            0x86 | 0x96 | 0x8E => {
                let a = self.addr(bus, mode);
                bus.write(a, self.x)
            }
            0x84 | 0x94 | 0x8C => {
                let a = self.addr(bus, mode);
                bus.write(a, self.y)
            }
            // Arithmetic and logic
            0x69 | 0x65 | 0x75 | 0x6D | 0x7D | 0x79 | 0x61 | 0x71 => {
                let v = load!();
                self.adc(v)
            }
            0xE9 | 0xE5 | 0xF5 | 0xED | 0xFD | 0xF9 | 0xE1 | 0xF1 => {
                let v = load!();
                self.adc(!v)
            }
            0x29 | 0x25 | 0x35 | 0x2D | 0x3D | 0x39 | 0x21 | 0x31 => {
                let v = load!();
                self.a = self.nz(self.a & v)
            }
            0x09 | 0x05 | 0x15 | 0x0D | 0x1D | 0x19 | 0x01 | 0x11 => {
                let v = load!();
                self.a = self.nz(self.a | v)
            }
            0x49 | 0x45 | 0x55 | 0x4D | 0x5D | 0x59 | 0x41 | 0x51 => {
                let v = load!();
                self.a = self.nz(self.a ^ v)
            }
            0xC9 | 0xC5 | 0xD5 | 0xCD | 0xDD | 0xD9 | 0xC1 | 0xD1 => {
                let v = load!();
                self.cmp(self.a, v)
            }
            0xE0 | 0xE4 | 0xEC => {
                let v = load!();
                self.cmp(self.x, v)
            }
            0xC0 | 0xC4 | 0xCC => {
                let v = load!();
                self.cmp(self.y, v)
            }
            0x24 | 0x2C => {
                let v = load!();
                self.set(Z, self.a & v == 0);
                self.p = (self.p & !(N | V)) | (v & (N | V));
            }
            // Shifts, rotates, increments
            0x0A | 0x06 | 0x16 | 0x0E | 0x1E => self.rmw(bus, mode, Cpu::asl),
            0x4A | 0x46 | 0x56 | 0x4E | 0x5E => self.rmw(bus, mode, Cpu::lsr),
            0x2A | 0x26 | 0x36 | 0x2E | 0x3E => self.rmw(bus, mode, Cpu::rol),
            0x6A | 0x66 | 0x76 | 0x6E | 0x7E => self.rmw(bus, mode, Cpu::ror),
            0xE6 | 0xF6 | 0xEE | 0xFE => self.rmw(bus, mode, Cpu::inc),
            0xC6 | 0xD6 | 0xCE | 0xDE => self.rmw(bus, mode, Cpu::dec),
            0xE8 => self.x = self.nz(self.x.wrapping_add(1)),
            0xC8 => self.y = self.nz(self.y.wrapping_add(1)),
            0xCA => self.x = self.nz(self.x.wrapping_sub(1)),
            0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
            // Transfers
            0xAA => self.x = self.nz(self.a),
            0xA8 => self.y = self.nz(self.a),
            0x8A => self.a = self.nz(self.x),
            0x98 => self.a = self.nz(self.y),
            0xBA => self.x = self.nz(self.s),
            0x9A => self.s = self.x,
            // Stack
            0x48 => self.push(bus, self.a),
            0x08 => self.push(bus, self.p | B | U),
            0x68 => {
                let v = self.pull(bus);
                self.a = self.nz(v)
            }
            0x28 => self.p = (self.pull(bus) & !B) | U,
            // Flags
            0x18 => self.p &= !C,
            0x38 => self.p |= C,
            0x58 => self.p &= !I,
            0x78 => self.p |= I,
            0xB8 => self.p &= !V,
            0xD8 => self.p &= !D,
            0xF8 => self.p |= D,
            // Branches
            0x10 => self.branch(bus, self.p & N == 0),
            0x30 => self.branch(bus, self.p & N != 0),
            0x50 => self.branch(bus, self.p & V == 0),
            0x70 => self.branch(bus, self.p & V != 0),
            0x90 => self.branch(bus, self.p & C == 0),
            0xB0 => self.branch(bus, self.p & C != 0),
            0xD0 => self.branch(bus, self.p & Z == 0),
            0xF0 => self.branch(bus, self.p & Z != 0),
            // Jumps
            0x4C | 0x6C => self.pc = self.addr(bus, mode),
            0x20 => {
                let target = self.fetch16(bus);
                let ret = self.pc.wrapping_sub(1);
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                self.pc = target;
            }
            0x60 => {
                let lo = self.pull(bus) as u16;
                let hi = self.pull(bus) as u16;
                self.pc = (lo | (hi << 8)).wrapping_add(1);
            }
            0x40 => {
                self.p = (self.pull(bus) & !B) | U;
                let lo = self.pull(bus) as u16;
                let hi = self.pull(bus) as u16;
                self.pc = lo | (hi << 8);
            }
            0x00 => {
                // BRK: the sound driver never uses it; treat as a stop.
                return Err(CallError::IllegalOpcode { pc, opcode: op });
            }
            0xEA => {}
            _ => unreachable!("opcode {op:02X} decoded above"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);
    impl Bus for Ram {
        fn read(&mut self, a: u16) -> u8 {
            self.0[a as usize]
        }
        fn write(&mut self, a: u16, v: u8) {
            self.0[a as usize] = v
        }
    }

    fn run(code: &[u8]) -> (Cpu, Ram) {
        let mut ram = Ram(vec![0; 0x10000]);
        ram.0[0x8000..0x8000 + code.len()].copy_from_slice(code);
        let mut cpu = Cpu::new();
        cpu.call(&mut ram, 0x8000, 10_000).expect("routine returns");
        (cpu, ram)
    }

    #[test]
    fn adc_sbc_flags() {
        // CLC; LDA #$7F; ADC #$01 -> $80, V set, C clear
        let (c, _) = run(&[0x18, 0xA9, 0x7F, 0x69, 0x01, 0x60]);
        assert_eq!(c.a, 0x80);
        assert_ne!(c.p & V, 0);
        assert_eq!(c.p & C, 0);
        assert_ne!(c.p & N, 0);
        // SEC; LDA #$00; SBC #$01 -> $FF, borrow (C clear)
        let (c, _) = run(&[0x38, 0xA9, 0x00, 0xE9, 0x01, 0x60]);
        assert_eq!(c.a, 0xFF);
        assert_eq!(c.p & C, 0);
        // decimal flag is ignored on the 2A03: SED; CLC; LDA #$09; ADC #$01 -> $0A
        let (c, _) = run(&[0xF8, 0x18, 0xA9, 0x09, 0x69, 0x01, 0x60]);
        assert_eq!(c.a, 0x0A);
    }

    #[test]
    fn loop_indexed_store_and_jsr() {
        // LDX #4; loop: TXA; STA $0200,X; DEX; BNE loop; JSR sub; RTS; sub: INC $0200; RTS
        let code = [
            0xA2, 0x04, 0x8A, 0x9D, 0x00, 0x02, 0xCA, 0xD0, 0xF9, 0x20, 0x0D, 0x80, 0x60, 0xEE,
            0x00, 0x02, 0x60,
        ];
        let (c, r) = run(&code);
        assert_eq!(&r.0[0x200..0x205], &[1, 1, 2, 3, 4]);
        assert_eq!(c.x, 0);
        assert_eq!(c.s, 0xFD, "stack balanced");
    }

    #[test]
    fn indirect_modes_and_jmp_indirect() {
        // $10/$11 -> $0300; LDY #2; LDA #$AB; STA ($10),Y; LDA #$34; STA $20; LDA #$80
        // STA $21... use JMP ($0020) to $8034 which does RTS
        let mut code = vec![
            0xA9, 0x00, 0x85, 0x10, 0xA9, 0x03, 0x85, 0x11, // ptr
            0xA0, 0x02, 0xA9, 0xAB, 0x91, 0x10, // STA ($10),Y
            0xA9, 0x20, 0x85, 0x20, 0xA9, 0x80, 0x85, 0x21, // $20 -> $8020
            0x6C, 0x20, 0x00, // JMP ($0020)
        ];
        code.resize(0x20, 0xEA);
        code.extend([0xA2, 0x01, 0xA1, 0x0F, 0x60]); // $8020: LDX #1; LDA ($0F,X); RTS
        let (c, r) = run(&code);
        assert_eq!(r.0[0x302], 0xAB);
        assert_eq!(c.a, r.0[0x300]);
    }

    #[test]
    fn rotates_and_compare() {
        // SEC; LDA #$80; ROL A -> $01, C=1; ROR A -> $80, C=1; CMP #$80 -> Z, C
        let (c, _) = run(&[0x38, 0xA9, 0x80, 0x2A, 0x6A, 0xC9, 0x80, 0x60]);
        assert_eq!(c.a, 0x80);
        assert_ne!(c.p & Z, 0);
        assert_ne!(c.p & C, 0);
    }

    #[test]
    fn illegal_opcode_and_timeout() {
        let mut ram = Ram(vec![0; 0x10000]);
        ram.0[0x8000] = 0x02;
        let mut cpu = Cpu::new();
        assert!(matches!(
            cpu.call(&mut ram, 0x8000, 10),
            Err(CallError::IllegalOpcode { opcode: 0x02, .. })
        ));
        ram.0[0x8000..0x8003].copy_from_slice(&[0x4C, 0x00, 0x80]);
        let mut cpu = Cpu::new();
        assert_eq!(cpu.call(&mut ram, 0x8000, 100), Err(CallError::Timeout));
    }
}
