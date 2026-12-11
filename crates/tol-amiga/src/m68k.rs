//! A small 68000 interpreter for running the game's own event scripts
//! (quest hand-ins, conversation actions, door and stairs hooks) against
//! a model of its memory.
//!
//! It covers the integer instructions those scripts use: moves, the
//! arithmetic and logic group, compares and tests, bit operations,
//! shifts, branches, `DBcc`, `Scc`, calls and returns, `LEA`/`PEA`,
//! `MOVEM`, `EXT`, `SWAP`, `MULU`/`MULS`, `EXG`. Anything else stops the
//! run with [`Stop::Unknown`]. The caller supplies the memory ([`Bus`])
//! and can take over any routine ([`Hooks::native`]), which is how
//! drawing, sound, the message queue and the item lists are handled by
//! the remake instead. No game code or data is in this file.

/// Memory as seen by the interpreter (big-endian, byte addressed).
pub trait Bus {
    fn read8(&mut self, a: u32) -> u8;
    fn write8(&mut self, a: u32, v: u8);
    fn read16(&mut self, a: u32) -> u16 {
        u16::from_be_bytes([self.read8(a), self.read8(a.wrapping_add(1))])
    }
    fn read32(&mut self, a: u32) -> u32 {
        ((self.read16(a) as u32) << 16) | self.read16(a.wrapping_add(2)) as u32
    }
    fn write16(&mut self, a: u32, v: u16) {
        let b = v.to_be_bytes();
        self.write8(a, b[0]);
        self.write8(a.wrapping_add(1), b[1]);
    }
    fn write32(&mut self, a: u32, v: u32) {
        self.write16(a, (v >> 16) as u16);
        self.write16(a.wrapping_add(2), v as u16);
    }
}

/// Routines the caller runs natively.
pub trait Hooks {
    /// Called whenever execution reaches `pc` as a routine entry (a call
    /// or a tail jump). Return `true` when handled: the interpreter then
    /// returns from the routine as if it had run.
    fn native(&mut self, cpu: &mut Cpu, bus: &mut dyn Bus, pc: u32) -> bool;
}

/// Why a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The entry routine returned.
    Returned,
    /// Execution reached one of the stop addresses.
    At(u32),
    /// The step limit was hit (a loop that never ends).
    Limit,
    /// An instruction outside the supported set.
    Unknown { pc: u32, op: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    B,
    W,
    L,
}

impl Size {
    fn bytes(self) -> u32 {
        match self {
            Size::B => 1,
            Size::W => 2,
            Size::L => 4,
        }
    }
    fn mask(self) -> u32 {
        match self {
            Size::B => 0xFF,
            Size::W => 0xFFFF,
            Size::L => 0xFFFF_FFFF,
        }
    }
    fn msb(self) -> u32 {
        match self {
            Size::B => 0x80,
            Size::W => 0x8000,
            Size::L => 0x8000_0000,
        }
    }
    /// The usual `ss` field: 00 byte, 01 word, 10 long.
    fn from_ss(ss: u16) -> Option<Size> {
        match ss {
            0 => Some(Size::B),
            1 => Some(Size::W),
            2 => Some(Size::L),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Ea {
    D(usize),
    A(usize),
    Mem(u32),
    Imm(u32),
}

/// Return address pushed for the entry routine.
const SENTINEL: u32 = 0xFFFF_FFF0;

/// The registers and condition codes.
#[derive(Debug, Clone, Default)]
pub struct Cpu {
    pub d: [u32; 8],
    pub a: [u32; 8],
    pub pc: u32,
    pub x: bool,
    pub n: bool,
    pub z: bool,
    pub v: bool,
    pub c: bool,
}

fn sext(v: u32, s: Size) -> i64 {
    match s {
        Size::B => v as u8 as i8 as i64,
        Size::W => v as u16 as i16 as i64,
        Size::L => v as i32 as i64,
    }
}

impl Cpu {
    /// A CPU with the stack pointer at `sp`.
    pub fn new(sp: u32) -> Cpu {
        let mut c = Cpu::default();
        c.a[7] = sp;
        c
    }

    pub fn push32(&mut self, bus: &mut dyn Bus, v: u32) {
        self.a[7] = self.a[7].wrapping_sub(4);
        bus.write32(self.a[7], v);
    }

    pub fn pop32(&mut self, bus: &mut dyn Bus) -> u32 {
        let v = bus.read32(self.a[7]);
        self.a[7] = self.a[7].wrapping_add(4);
        v
    }

    /// The long at `4 * n` bytes above the return address on the stack
    /// (`n = 0`: the first argument of a routine just entered).
    pub fn arg(&self, bus: &mut dyn Bus, n: u32) -> u32 {
        bus.read32(self.a[7].wrapping_add(4 + 4 * n))
    }

    /// Calls the routine at `entry` and runs until it returns, `stops`
    /// is reached, or `max_steps` instructions have run.
    pub fn call(
        &mut self,
        bus: &mut dyn Bus,
        hooks: &mut dyn Hooks,
        entry: u32,
        stops: &[u32],
        max_steps: usize,
    ) -> Stop {
        self.push32(bus, SENTINEL);
        self.pc = entry;
        let mut entering = true;
        for _ in 0..max_steps {
            if self.pc == SENTINEL {
                return Stop::Returned;
            }
            if stops.contains(&self.pc) {
                return Stop::At(self.pc);
            }
            if entering && hooks.native(self, bus, self.pc) {
                self.pc = self.pop32(bus);
                entering = false;
                continue;
            }
            let pc = self.pc;
            match self.step(bus) {
                Ok(e) => entering = e,
                Err(op) => return Stop::Unknown { pc, op },
            }
        }
        Stop::Limit
    }

    fn fetch16(&mut self, bus: &mut dyn Bus) -> u16 {
        let v = bus.read16(self.pc);
        self.pc = self.pc.wrapping_add(2);
        v
    }

    fn fetch32(&mut self, bus: &mut dyn Bus) -> u32 {
        let v = bus.read32(self.pc);
        self.pc = self.pc.wrapping_add(4);
        v
    }

    fn index(&mut self, bus: &mut dyn Bus, base: u32) -> u32 {
        let ext = self.fetch16(bus);
        let r = ((ext >> 12) & 7) as usize;
        let reg = if ext & 0x8000 != 0 {
            self.a[r]
        } else {
            self.d[r]
        };
        let x = if ext & 0x0800 != 0 {
            reg
        } else {
            reg as u16 as i16 as i32 as u32
        };
        base.wrapping_add(x)
            .wrapping_add(ext as u8 as i8 as i32 as u32)
    }

    /// Decodes an effective address (mode, register) for an operand of
    /// size `s`, applying post-increment / pre-decrement.
    fn ea(&mut self, bus: &mut dyn Bus, mode: u16, reg: u16, s: Size) -> Option<Ea> {
        let r = reg as usize;
        let step = if r == 7 && s == Size::B { 2 } else { s.bytes() };
        Some(match mode {
            0 => Ea::D(r),
            1 => Ea::A(r),
            2 => Ea::Mem(self.a[r]),
            3 => {
                let a = self.a[r];
                self.a[r] = a.wrapping_add(step);
                Ea::Mem(a)
            }
            4 => {
                self.a[r] = self.a[r].wrapping_sub(step);
                Ea::Mem(self.a[r])
            }
            5 => {
                let d = self.fetch16(bus) as i16 as i32 as u32;
                Ea::Mem(self.a[r].wrapping_add(d))
            }
            6 => {
                let b = self.a[r];
                Ea::Mem(self.index(bus, b))
            }
            7 => match reg {
                0 => Ea::Mem(self.fetch16(bus) as i16 as i32 as u32),
                1 => Ea::Mem(self.fetch32(bus)),
                2 => {
                    let base = self.pc;
                    let d = self.fetch16(bus) as i16 as i32 as u32;
                    Ea::Mem(base.wrapping_add(d))
                }
                3 => {
                    let base = self.pc;
                    Ea::Mem(self.index(bus, base))
                }
                4 => Ea::Imm(match s {
                    Size::B => self.fetch16(bus) as u32 & 0xFF,
                    Size::W => self.fetch16(bus) as u32,
                    Size::L => self.fetch32(bus),
                }),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The address of a control effective address (LEA, PEA, JSR).
    fn ea_addr(&mut self, bus: &mut dyn Bus, mode: u16, reg: u16) -> Option<u32> {
        match self.ea(bus, mode, reg, Size::L)? {
            Ea::Mem(a) => Some(a),
            _ => None,
        }
    }

    fn read(&mut self, bus: &mut dyn Bus, e: Ea, s: Size) -> u32 {
        match e {
            Ea::D(r) => self.d[r] & s.mask(),
            Ea::A(r) => self.a[r] & s.mask(),
            Ea::Imm(v) => v & s.mask(),
            Ea::Mem(a) => match s {
                Size::B => bus.read8(a) as u32,
                Size::W => bus.read16(a) as u32,
                Size::L => bus.read32(a),
            },
        }
    }

    fn write(&mut self, bus: &mut dyn Bus, e: Ea, s: Size, v: u32) {
        match e {
            Ea::D(r) => self.d[r] = (self.d[r] & !s.mask()) | (v & s.mask()),
            Ea::A(r) => self.a[r] = v,
            Ea::Imm(_) => {}
            Ea::Mem(a) => match s {
                Size::B => bus.write8(a, v as u8),
                Size::W => bus.write16(a, v as u16),
                Size::L => bus.write32(a, v),
            },
        }
    }

    fn set_nz(&mut self, v: u32, s: Size) {
        let v = v & s.mask();
        self.n = v & s.msb() != 0;
        self.z = v == 0;
    }

    fn logic_flags(&mut self, v: u32, s: Size) {
        self.set_nz(v, s);
        self.v = false;
        self.c = false;
    }

    fn add(&mut self, a: u32, b: u32, s: Size, setx: bool) -> u32 {
        let m = s.mask();
        let r = (a as u64 & m as u64) + (b as u64 & m as u64);
        let res = r as u32 & m;
        self.set_nz(res, s);
        self.c = r > m as u64;
        let (sa, sb, sr) = (a & s.msb() != 0, b & s.msb() != 0, res & s.msb() != 0);
        self.v = sa == sb && sr != sa;
        if setx {
            self.x = self.c;
        }
        res
    }

    /// `a - b` with the flags of SUB / CMP.
    fn sub(&mut self, a: u32, b: u32, s: Size, setx: bool) -> u32 {
        let m = s.mask();
        let (a, b) = (a & m, b & m);
        let res = a.wrapping_sub(b) & m;
        self.set_nz(res, s);
        self.c = b > a;
        let (sa, sb, sr) = (a & s.msb() != 0, b & s.msb() != 0, res & s.msb() != 0);
        self.v = sa != sb && sr != sa;
        if setx {
            self.x = self.c;
        }
        res
    }

    fn cond(&self, cc: u16) -> bool {
        match cc {
            0 => true,
            1 => false,
            2 => !self.c && !self.z,
            3 => self.c || self.z,
            4 => !self.c,
            5 => self.c,
            6 => !self.z,
            7 => self.z,
            8 => !self.v,
            9 => self.v,
            10 => !self.n,
            11 => self.n,
            12 => self.n == self.v,
            13 => self.n != self.v,
            14 => !self.z && self.n == self.v,
            _ => self.z || self.n != self.v,
        }
    }

    /// Runs one instruction. Returns whether the next instruction is a
    /// routine entry (after a call or jump), or the unknown opcode.
    fn step(&mut self, bus: &mut dyn Bus) -> Result<bool, u16> {
        let start = self.pc;
        let op = self.fetch16(bus);
        let bad = |_: ()| op;
        let mode = (op >> 3) & 7;
        let reg = op & 7;
        let rn = ((op >> 9) & 7) as usize;
        match op >> 12 {
            0x0 => {
                if op & 0x0100 != 0 || op & 0x0F00 == 0x0800 {
                    // Bit operations: dynamic (bit number in Dn) or static.
                    if mode == 1 {
                        return Err(op); // MOVEP
                    }
                    let bit = if op & 0x0100 != 0 {
                        self.d[rn]
                    } else {
                        self.fetch16(bus) as u32
                    };
                    let s = if mode == 0 { Size::L } else { Size::B };
                    let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                    let bit = bit % if s == Size::L { 32 } else { 8 };
                    let v = self.read(bus, e, s);
                    self.z = v & (1 << bit) == 0;
                    let nv = match (op >> 6) & 3 {
                        0 => return Ok(false),
                        1 => v ^ (1 << bit),
                        2 => v & !(1 << bit),
                        _ => v | (1 << bit),
                    };
                    self.write(bus, e, s, nv);
                    return Ok(false);
                }
                let s = Size::from_ss((op >> 6) & 3).ok_or(op)?;
                let imm = match s {
                    Size::L => self.fetch32(bus),
                    _ => self.fetch16(bus) as u32 & s.mask(),
                };
                if mode == 7 && reg == 4 {
                    return Err(op); // to CCR / SR
                }
                let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                let v = self.read(bus, e, s);
                let r = match (op >> 9) & 7 {
                    0 => {
                        let r = v | imm;
                        self.logic_flags(r, s);
                        r
                    }
                    1 => {
                        let r = v & imm;
                        self.logic_flags(r, s);
                        r
                    }
                    2 => self.sub(v, imm, s, true),
                    3 => self.add(v, imm, s, true),
                    5 => {
                        let r = v ^ imm;
                        self.logic_flags(r, s);
                        r
                    }
                    6 => {
                        self.sub(v, imm, s, false);
                        return Ok(false);
                    }
                    _ => return Err(op),
                };
                self.write(bus, e, s, r);
            }
            0x1..=0x3 => {
                let s = match op >> 12 {
                    1 => Size::B,
                    3 => Size::W,
                    _ => Size::L,
                };
                let src = self.ea(bus, mode, reg, s).ok_or(op)?;
                let v = self.read(bus, src, s);
                let dmode = (op >> 6) & 7;
                if dmode == 1 {
                    // MOVEA: word sign-extends.
                    self.a[rn] = if s == Size::W { sext(v, s) as u32 } else { v };
                    return Ok(false);
                }
                let dst = self.ea(bus, dmode, rn as u16, s).ok_or(op)?;
                self.write(bus, dst, s, v);
                self.logic_flags(v, s);
            }
            0x4 => return self.group4(bus, op, start).map_err(bad),
            0x5 => {
                let cc = (op >> 8) & 15;
                if (op >> 6) & 3 == 3 {
                    if mode == 1 {
                        // DBcc
                        let d = self.fetch16(bus) as i16 as i32 as u32;
                        if !self.cond(cc) {
                            let cnt = (self.d[reg as usize] as u16).wrapping_sub(1);
                            self.d[reg as usize] =
                                (self.d[reg as usize] & 0xFFFF_0000) | cnt as u32;
                            if cnt != 0xFFFF {
                                self.pc = start.wrapping_add(2).wrapping_add(d);
                            }
                        }
                        return Ok(false);
                    }
                    // Scc
                    let e = self.ea(bus, mode, reg, Size::B).ok_or(op)?;
                    let v = if self.cond(cc) { 0xFF } else { 0 };
                    self.write(bus, e, Size::B, v);
                    return Ok(false);
                }
                let s = Size::from_ss((op >> 6) & 3).ok_or(op)?;
                let q = match (op >> 9) & 7 {
                    0 => 8,
                    n => n as u32,
                };
                let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                if let Ea::A(r) = e {
                    self.a[r] = if op & 0x0100 != 0 {
                        self.a[r].wrapping_sub(q)
                    } else {
                        self.a[r].wrapping_add(q)
                    };
                    return Ok(false);
                }
                let v = self.read(bus, e, s);
                let r = if op & 0x0100 != 0 {
                    self.sub(v, q, s, true)
                } else {
                    self.add(v, q, s, true)
                };
                self.write(bus, e, s, r);
            }
            0x6 => {
                let cc = (op >> 8) & 15;
                let mut d = op as u8 as i8 as i32 as u32;
                if op & 0xFF == 0 {
                    d = self.fetch16(bus) as i16 as i32 as u32;
                }
                let target = start.wrapping_add(2).wrapping_add(d);
                if cc == 1 {
                    // BSR
                    let ret = self.pc;
                    self.push32(bus, ret);
                    self.pc = target;
                    return Ok(true);
                }
                if self.cond(cc) {
                    self.pc = target;
                    return Ok(cc == 0);
                }
            }
            0x7 => {
                if op & 0x0100 != 0 {
                    return Err(op);
                }
                let v = op as u8 as i8 as i32 as u32;
                self.d[rn] = v;
                self.logic_flags(v, Size::L);
            }
            0x8 | 0xC => {
                let opmode = (op >> 6) & 7;
                if opmode == 3 || opmode == 7 {
                    let e = self.ea(bus, mode, reg, Size::W).ok_or(op)?;
                    let src = self.read(bus, e, Size::W);
                    if op >> 12 == 0x8 {
                        return Err(op); // DIVU / DIVS
                    }
                    let r = if opmode == 3 {
                        (self.d[rn] & 0xFFFF) * src
                    } else {
                        (sext(self.d[rn], Size::W) * sext(src, Size::W)) as u32
                    };
                    self.d[rn] = r;
                    self.logic_flags(r, Size::L);
                    return Ok(false);
                }
                if op >> 12 == 0xC && op & 0x0130 == 0x0100 {
                    // EXG
                    let ry = reg as usize;
                    match (op >> 3) & 0x1F {
                        0x08 => self.d.swap(rn, ry),
                        0x09 => self.a.swap(rn, ry),
                        0x11 => std::mem::swap(&mut self.d[rn], &mut self.a[ry]),
                        _ => return Err(op),
                    }
                    return Ok(false);
                }
                let s = Size::from_ss(opmode & 3).ok_or(op)?;
                let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                let a = self.read(bus, e, s);
                let b = self.d[rn];
                let r = if op >> 12 == 0x8 { a | b } else { a & b };
                self.logic_flags(r, s);
                if opmode & 4 != 0 {
                    self.write(bus, e, s, r);
                } else {
                    self.write(bus, Ea::D(rn), s, r);
                }
            }
            0x9 | 0xD => {
                let opmode = (op >> 6) & 7;
                let is_sub = op >> 12 == 0x9;
                if opmode == 3 || opmode == 7 {
                    // ADDA / SUBA
                    let s = if opmode == 3 { Size::W } else { Size::L };
                    let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                    let v = sext(self.read(bus, e, s), s) as u32;
                    self.a[rn] = if is_sub {
                        self.a[rn].wrapping_sub(v)
                    } else {
                        self.a[rn].wrapping_add(v)
                    };
                    return Ok(false);
                }
                let s = Size::from_ss(opmode & 3).ok_or(op)?;
                if opmode & 4 != 0 && mode <= 1 {
                    return Err(op); // ADDX / SUBX
                }
                let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                let ev = self.read(bus, e, s);
                if opmode & 4 != 0 {
                    let dv = self.d[rn];
                    let r = if is_sub {
                        self.sub(ev, dv, s, true)
                    } else {
                        self.add(ev, dv, s, true)
                    };
                    self.write(bus, e, s, r);
                } else {
                    let dv = self.d[rn];
                    let r = if is_sub {
                        self.sub(dv, ev, s, true)
                    } else {
                        self.add(dv, ev, s, true)
                    };
                    self.write(bus, Ea::D(rn), s, r);
                }
            }
            0xB => {
                let opmode = (op >> 6) & 7;
                if opmode == 3 || opmode == 7 {
                    // CMPA
                    let s = if opmode == 3 { Size::W } else { Size::L };
                    let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                    let v = sext(self.read(bus, e, s), s) as u32;
                    let a = self.a[rn];
                    self.sub(a, v, Size::L, false);
                    return Ok(false);
                }
                let s = Size::from_ss(opmode & 3).ok_or(op)?;
                if opmode & 4 != 0 {
                    if mode == 1 {
                        return Err(op); // CMPM
                    }
                    // EOR
                    let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                    let r = self.read(bus, e, s) ^ self.d[rn];
                    self.logic_flags(r, s);
                    self.write(bus, e, s, r);
                } else {
                    let e = self.ea(bus, mode, reg, s).ok_or(op)?;
                    let v = self.read(bus, e, s);
                    let dv = self.d[rn];
                    self.sub(dv, v, s, false);
                }
            }
            0xE => {
                let s = Size::from_ss((op >> 6) & 3).ok_or(op)?;
                let cnt = if op & 0x20 != 0 {
                    self.d[rn] % 64
                } else {
                    match rn {
                        0 => 8,
                        n => n as u32,
                    }
                };
                let left = op & 0x0100 != 0;
                let r = reg as usize;
                let mut v = self.d[r] & s.mask();
                let bits = s.bytes() * 8;
                self.c = false;
                self.v = false;
                for _ in 0..cnt {
                    match (op >> 3) & 3 {
                        0 | 1 => {
                            if left {
                                self.c = v & s.msb() != 0;
                                v = (v << 1) & s.mask();
                            } else {
                                self.c = v & 1 != 0;
                                let fill = if (op >> 3) & 3 == 0 { v & s.msb() } else { 0 };
                                v = (v >> 1) | fill;
                            }
                            self.x = self.c;
                        }
                        3 => {
                            if left {
                                let top = v & s.msb() != 0;
                                v = ((v << 1) | top as u32) & s.mask();
                                self.c = top;
                            } else {
                                let low = v & 1 != 0;
                                v = (v >> 1) | if low { s.msb() } else { 0 };
                                self.c = low;
                            }
                        }
                        _ => return Err(op), // ROXL / ROXR
                    }
                }
                let _ = bits;
                self.set_nz(v, s);
                self.write(bus, Ea::D(r), s, v);
            }
            _ => return Err(op),
        }
        Ok(false)
    }

    fn group4(&mut self, bus: &mut dyn Bus, op: u16, start: u32) -> Result<bool, ()> {
        let mode = (op >> 3) & 7;
        let reg = op & 7;
        let rn = ((op >> 9) & 7) as usize;
        if op == 0x4E75 {
            self.pc = self.pop32(bus);
            return Ok(false);
        }
        if op == 0x4E71 {
            return Ok(false);
        }
        if op & 0x01C0 == 0x01C0 {
            // LEA
            self.a[rn] = self.ea_addr(bus, mode, reg).ok_or(())?;
            return Ok(false);
        }
        match op & 0xFFC0 {
            0x4E80 => {
                // JSR
                let t = self.ea_addr(bus, mode, reg).ok_or(())?;
                let ret = self.pc;
                self.push32(bus, ret);
                self.pc = t;
                return Ok(true);
            }
            0x4EC0 => {
                // JMP
                self.pc = self.ea_addr(bus, mode, reg).ok_or(())?;
                return Ok(true);
            }
            0x4840 if mode == 0 => {
                // SWAP
                let v = self.d[reg as usize].rotate_left(16);
                self.d[reg as usize] = v;
                self.logic_flags(v, Size::L);
                return Ok(false);
            }
            0x4840 => {
                // PEA
                let a = self.ea_addr(bus, mode, reg).ok_or(())?;
                self.push32(bus, a);
                return Ok(false);
            }
            0x4880 | 0x48C0 if mode == 0 => {
                // EXT
                let r = reg as usize;
                let v = if op & 0x40 == 0 {
                    let v = self.d[r] as u8 as i8 as i16 as u16 as u32;
                    self.d[r] = (self.d[r] & 0xFFFF_0000) | v;
                    self.logic_flags(v, Size::W);
                    return Ok(false);
                } else {
                    self.d[r] as u16 as i16 as i32 as u32
                };
                self.d[r] = v;
                self.logic_flags(v, Size::L);
                return Ok(false);
            }
            0x4880 | 0x48C0 | 0x4C80 | 0x4CC0 => {
                // MOVEM
                let s = if op & 0x40 != 0 { Size::L } else { Size::W };
                let mask = self.fetch16(bus);
                let to_mem = op & 0x0400 == 0;
                if to_mem && mode == 4 {
                    // Pre-decrement: mask bit 0 = A7 ... bit 15 = D0.
                    let mut a = self.a[reg as usize];
                    for i in 0..16 {
                        if mask & (1 << i) != 0 {
                            let r = 15 - i;
                            let v = if r < 8 { self.d[r] } else { self.a[r - 8] };
                            a = a.wrapping_sub(s.bytes());
                            self.write(bus, Ea::Mem(a), s, v);
                        }
                    }
                    self.a[reg as usize] = a;
                    return Ok(false);
                }
                let mut a = if mode == 3 {
                    self.a[reg as usize]
                } else {
                    self.ea_addr(bus, mode, reg).ok_or(())?
                };
                for r in 0..16 {
                    if mask & (1 << r) != 0 {
                        if to_mem {
                            let v = if r < 8 { self.d[r] } else { self.a[r - 8] };
                            self.write(bus, Ea::Mem(a), s, v);
                        } else {
                            let v = self.read(bus, Ea::Mem(a), s);
                            let v = if s == Size::W { sext(v, s) as u32 } else { v };
                            if r < 8 {
                                self.d[r] = v;
                            } else {
                                self.a[r - 8] = v;
                            }
                        }
                        a = a.wrapping_add(s.bytes());
                    }
                }
                if mode == 3 {
                    self.a[reg as usize] = a;
                }
                return Ok(false);
            }
            _ => {}
        }
        let s = Size::from_ss((op >> 6) & 3);
        match op & 0xFF00 {
            0x4200 => {
                // CLR
                let s = s.ok_or(())?;
                let e = self.ea(bus, mode, reg, s).ok_or(())?;
                self.write(bus, e, s, 0);
                self.logic_flags(0, s);
            }
            0x4A00 => {
                // TST
                let s = s.ok_or(())?;
                let e = self.ea(bus, mode, reg, s).ok_or(())?;
                let v = self.read(bus, e, s);
                self.logic_flags(v, s);
            }
            0x4400 => {
                // NEG
                let s = s.ok_or(())?;
                let e = self.ea(bus, mode, reg, s).ok_or(())?;
                let v = self.read(bus, e, s);
                let r = self.sub(0, v, s, true);
                self.write(bus, e, s, r);
            }
            0x4600 => {
                // NOT
                let s = s.ok_or(())?;
                let e = self.ea(bus, mode, reg, s).ok_or(())?;
                let r = !self.read(bus, e, s);
                self.logic_flags(r, s);
                self.write(bus, e, s, r);
            }
            _ => {
                let _ = start;
                return Err(());
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);
    impl Bus for Ram {
        fn read8(&mut self, a: u32) -> u8 {
            *self.0.get(a as usize).unwrap_or(&0)
        }
        fn write8(&mut self, a: u32, v: u8) {
            if let Some(b) = self.0.get_mut(a as usize) {
                *b = v;
            }
        }
    }
    struct NoHooks(Vec<u32>);
    impl Hooks for NoHooks {
        fn native(&mut self, _: &mut Cpu, _: &mut dyn Bus, pc: u32) -> bool {
            if pc == 0x200 {
                self.0.push(pc);
                return true;
            }
            false
        }
    }

    fn ram(code: &[u16]) -> Ram {
        let mut r = Ram(vec![0; 0x2000]);
        for (i, w) in code.iter().enumerate() {
            r.write16(0x100 + 2 * i as u32, *w);
        }
        r
    }

    #[test]
    fn moves_compares_and_branches() {
        // moveq #5,d0; move.w d0,$1000.w... use abs.l:
        // move.w #$1234,$00001000; cmpi.w #$1234,$00001000; bne +4;
        // move.b #$7f,$00001002; rts
        let mut r = ram(&[
            0x33FC, 0x1234, 0x0000, 0x1000, 0x0C79, 0x1234, 0x0000, 0x1000, 0x6608, 0x13FC, 0x007F,
            0x0000, 0x1002, 0x4E75,
        ]);
        let mut c = Cpu::new(0x1F00);
        let s = c.call(&mut r, &mut NoHooks(vec![]), 0x100, &[], 100);
        assert_eq!(s, Stop::Returned);
        assert_eq!(r.read16(0x1000), 0x1234);
        assert_eq!(r.read8(0x1002), 0x7F);
    }

    #[test]
    fn loops_calls_and_native_routines() {
        // moveq #3,d1; lea $00001000,a0; L: addq.b #1,(a0)+; dbra d1,L;
        // jsr $00000200 (native); bsr.w sub; rts; sub: moveq #-1,d2; rts
        let mut r = ram(&[
            0x7203, 0x41F9, 0x0000, 0x1000, 0x5218, 0x51C9, 0xFFFC, 0x4EB9, 0x0000, 0x0200, 0x6100,
            0x0004, 0x4E75, 0x74FF, 0x4E75,
        ]);
        let mut c = Cpu::new(0x1F00);
        let mut h = NoHooks(vec![]);
        assert_eq!(c.call(&mut r, &mut h, 0x100, &[], 1000), Stop::Returned);
        assert_eq!(r.read32(0x1000), 0x0101_0101);
        assert_eq!(h.0, vec![0x200]);
        assert_eq!(c.d[2], 0xFFFF_FFFF);
    }

    #[test]
    fn stops_and_unknown() {
        let mut r = ram(&[0x4E71, 0x4E71, 0xFFFF]);
        let mut c = Cpu::new(0x1F00);
        assert_eq!(
            c.call(&mut r, &mut NoHooks(vec![]), 0x100, &[0x102], 10),
            Stop::At(0x102)
        );
        let mut c = Cpu::new(0x1F00);
        assert_eq!(
            c.call(&mut r, &mut NoHooks(vec![]), 0x100, &[], 10),
            Stop::Unknown {
                pc: 0x104,
                op: 0xFFFF
            }
        );
    }

    #[test]
    fn movem_round_trip_and_flags() {
        // movem.l d0-d1,-(a7); moveq #0,d0; moveq #0,d1; movem.l (a7)+,d0-d1;
        // subq.w #1,d0 (flags); rts
        let mut r = ram(&[
            0x48E7, 0xC000, 0x7000, 0x7200, 0x4CDF, 0x0003, 0x5340, 0x4E75,
        ]);
        let mut c = Cpu::new(0x1F00);
        c.d[0] = 1;
        c.d[1] = 0x55;
        c.call(&mut r, &mut NoHooks(vec![]), 0x100, &[], 100);
        assert_eq!(c.d[1], 0x55);
        assert_eq!(c.d[0], 0);
        assert!(c.z);
    }
}
