//! Runs the game's own sound driver (PRG bank 0) once per NTSC frame on
//! the embedded 6502, feeding its register writes to the APU.

use crate::apu::{Apu, CPU_HZ};
use crate::cpu::{Bus, CallError, Cpu};

/// Size of one PRG bank (the driver and all music data live in bank 0).
pub const BANK_SIZE: usize = 0x4000;
/// Driver entry points in bank 0.
pub const INIT: u16 = 0x8000;
pub const PLAY: u16 = 0x8003;
/// Zero-page byte the game writes a sound command to (bit 7 set =
/// pending). `$80`-`$86` start a song, `$87`-`$AD` sound effects, `$FE`
/// stops the effects and `$FF` stops everything.
pub const COMMAND: u16 = 0x00EF;
/// Bytes at $8000 that identify the driver: `JMP $84FF` (init) and
/// `JSR $8492` (the play routine's command check).
pub const SIGNATURE: [u8; 6] = [0x4C, 0xFF, 0x84, 0x20, 0x92, 0x84];
/// NTSC frame rate (the driver is ticked from the NMI).
pub const FRAME_HZ: f64 = CPU_HZ / 29_780.5;
/// Steps allowed per driver call before giving up (a real frame has
/// fewer than 10,000 instructions of CPU time in total).
const STEP_BUDGET: u32 = 20_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverError {
    /// The bank is not 16 KiB.
    BankSize(usize),
    /// Bank 0 does not start with the Times of Lore sound driver.
    NotTheDriver,
    /// The driver ran into something this core cannot run.
    Cpu(CallError),
}

impl std::fmt::Display for DriverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DriverError::BankSize(n) => write!(f, "PRG bank 0 is {n} bytes, expected 16384"),
            DriverError::NotTheDriver => {
                write!(f, "PRG bank 0 does not hold the Times of Lore sound driver")
            }
            DriverError::Cpu(e) => write!(f, "sound driver stopped: {e:?}"),
        }
    }
}

impl std::error::Error for DriverError {}

struct NesBus {
    ram: Box<[u8; 0x800]>,
    bank0: Box<[u8]>,
    apu: Apu,
    log: Option<Vec<(u16, u8)>>,
}

impl Bus for NesBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x7FF) as usize],
            0x4015 => self.apu.status(),
            0x8000..=0xBFFF => self.bank0[(addr - 0x8000) as usize],
            _ => 0,
        }
    }
    fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x0000..=0x1FFF => self.ram[(addr & 0x7FF) as usize] = v,
            0x4000..=0x4017 => {
                if let Some(l) = self.log.as_mut() {
                    l.push((addr, v));
                }
                self.apu.write(addr, v)
            }
            _ => {}
        }
    }
}

/// The sound driver with its APU: give it commands, pull samples.
pub struct Driver {
    cpu: Cpu,
    bus: NesBus,
    pending: Option<u8>,
    frame_frac: f64,
    buf: Vec<f32>,
    pos: usize,
    frames: u64,
    failed: Option<DriverError>,
}

impl Driver {
    /// Build a driver from PRG bank 0 (16 KiB) of the player's ROM.
    pub fn new(bank0: &[u8], sample_rate: u32) -> Result<Driver, DriverError> {
        if bank0.len() != BANK_SIZE {
            return Err(DriverError::BankSize(bank0.len()));
        }
        if bank0[..SIGNATURE.len()] != SIGNATURE {
            return Err(DriverError::NotTheDriver);
        }
        let mut d = Driver {
            cpu: Cpu::new(),
            bus: NesBus {
                ram: Box::new([0; 0x800]),
                bank0: bank0.into(),
                apu: Apu::new(sample_rate),
                log: None,
            },
            pending: None,
            frame_frac: 0.0,
            buf: Vec::with_capacity(1024),
            pos: 0,
            frames: 0,
            failed: None,
        };
        // As at power-on (reset at $C000): frame counter in 4-step mode
        // with IRQs off, then the driver's init.
        d.bus.apu.write(0x4017, 0x40);
        d.call(INIT)?;
        Ok(d)
    }

    fn call(&mut self, addr: u16) -> Result<(), DriverError> {
        self.cpu.s = 0xFF;
        self.cpu
            .call(&mut self.bus, addr, STEP_BUDGET)
            .map(|_| ())
            .map_err(DriverError::Cpu)
    }

    /// Queue a raw driver command (`$80`-`$AD`, `$FE`, `$FF`). It is
    /// handed to the driver at the start of the next frame, as the game's
    /// NMI does.
    pub fn command(&mut self, cmd: u8) {
        self.pending = Some(cmd);
    }

    /// Mute channels (bit 0 pulse 1, 1 pulse 2, 2 triangle, 3 noise).
    pub fn set_mute(&mut self, mask: u8) {
        self.bus.apu.mute = mask;
    }

    /// Frames run so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Set if the driver hit something the CPU core could not run; the
    /// player then outputs silence.
    pub fn error(&self) -> Option<&DriverError> {
        self.failed.as_ref()
    }

    /// Start (or stop) recording APU register writes.
    pub fn log_writes(&mut self, on: bool) {
        self.bus.log = on.then(Vec::new);
    }

    /// Take the APU register writes recorded since the last call.
    pub fn take_writes(&mut self) -> Vec<(u16, u8)> {
        self.bus
            .log
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Read driver RAM (for tests and tools).
    pub fn peek(&self, addr: u16) -> u8 {
        self.bus.ram[(addr & 0x7FF) as usize]
    }

    /// Run one video frame: the driver's play routine, then a frame of APU
    /// time.
    pub fn run_frame(&mut self) {
        if self.failed.is_none() {
            if let Some(c) = self.pending.take() {
                self.bus.ram[COMMAND as usize] = c;
            }
            if let Err(e) = self.call(PLAY) {
                self.failed = Some(e);
                // Silence the APU.
                self.bus.apu.write(0x4015, 0);
            }
        }
        self.frame_frac += CPU_HZ / FRAME_HZ;
        let cycles = self.frame_frac as u32;
        self.frame_frac -= cycles as f64;
        if self.pos >= self.buf.len() {
            self.buf.clear();
            self.pos = 0;
        }
        self.bus.apu.run(cycles, &mut self.buf);
        self.frames += 1;
    }

    /// Fill `out` with mono samples, running frames as needed.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut i = 0;
        while i < out.len() {
            if self.pos >= self.buf.len() {
                self.run_frame();
                continue;
            }
            let n = (self.buf.len() - self.pos).min(out.len() - i);
            out[i..i + n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            i += n;
        }
    }

    /// True while a music channel is still playing. The driver keeps
    /// eight channel slots of 16 bytes at $0700 (four for music, four at
    /// $0740 for effects); bit 7 of a slot's first byte marks it active.
    pub fn music_active(&self) -> bool {
        (0..4).any(|c| self.peek(0x0700 + c * 0x10) & 0x80 != 0)
    }

    /// True while a sound effect channel is playing.
    pub fn sfx_active(&self) -> bool {
        (4..8).any(|c| self.peek(0x0700 + c * 0x10) & 0x80 != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_other_banks() {
        assert_eq!(
            Driver::new(&[0; 100], 44_100).err(),
            Some(DriverError::BankSize(100))
        );
        assert_eq!(
            Driver::new(&vec![0xFF; BANK_SIZE], 44_100).err(),
            Some(DriverError::NotTheDriver)
        );
    }

    #[test]
    fn runs_a_minimal_driver_at_the_frame_rate() {
        // The signature (JMP $84FF ; JSR $8492), then init = RTS and a
        // play routine that counts its calls in $10.
        let mut b = vec![0xEA; BANK_SIZE];
        b[..6].copy_from_slice(&SIGNATURE);
        b[0x4FF] = 0x60; // init: RTS
        b[0x492..0x495].copy_from_slice(&[0xE6, 0x10, 0x60]); // INC $10 ; RTS
        b[6] = 0x60; // after JSR $8492: RTS
        let mut d = Driver::new(&b, 48_000).unwrap();
        let mut out = vec![0f32; 48_000];
        d.render(&mut out);
        // one second of audio = about 60 frames
        assert!((60..=62).contains(&d.frames()), "{}", d.frames());
        assert_eq!(d.peek(0x10) as u64, d.frames());
        assert!(d.error().is_none());
    }

    #[test]
    fn a_crashing_driver_goes_silent() {
        let mut b = vec![0xEA; BANK_SIZE];
        b[..6].copy_from_slice(&SIGNATURE);
        b[0x4FF] = 0x60;
        b[0x492] = 0x02; // illegal opcode in the play routine
        let mut d = Driver::new(&b, 22_050).unwrap();
        let mut out = vec![1f32; 1000];
        d.render(&mut out);
        assert!(matches!(
            d.error(),
            Some(DriverError::Cpu(CallError::IllegalOpcode {
                opcode: 0x02,
                ..
            }))
        ));
        assert!(out.iter().all(|s| s.abs() < 1e-3));
    }
}
