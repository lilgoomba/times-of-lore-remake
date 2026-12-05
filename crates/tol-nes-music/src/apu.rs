//! The NES 2A03 audio unit (NTSC): two pulse channels, triangle and
//! noise. The DMC is not modelled because the Times of Lore driver never
//! uses it. Output is the standard non-linear mixer, box-filtered down to
//! the output sample rate and passed through the console's high-pass and
//! low-pass filters.

/// NTSC CPU clock in Hz.
pub const CPU_HZ: f64 = 1_789_773.0;

const LENGTH_TABLE: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];

const DUTY: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

const TRIANGLE: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

const NOISE_PERIOD: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

#[derive(Debug, Clone, Default)]
struct Envelope {
    start: bool,
    loop_: bool,
    constant: bool,
    volume: u8,
    divider: u8,
    decay: u8,
}

impl Envelope {
    fn write(&mut self, v: u8) {
        self.loop_ = v & 0x20 != 0;
        self.constant = v & 0x10 != 0;
        self.volume = v & 0x0F;
    }
    fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.volume;
        } else if self.divider == 0 {
            self.divider = self.volume;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.loop_ {
                self.decay = 15;
            }
        } else {
            self.divider -= 1;
        }
    }
    fn output(&self) -> u8 {
        if self.constant {
            self.volume
        } else {
            self.decay
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Pulse {
    second: bool,
    enabled: bool,
    duty: u8,
    step: u8,
    timer: u16,
    period: u16,
    length: u8,
    env: Envelope,
    sweep_enabled: bool,
    sweep_period: u8,
    sweep_negate: bool,
    sweep_shift: u8,
    sweep_divider: u8,
    sweep_reload: bool,
}

impl Pulse {
    fn write(&mut self, reg: u16, v: u8) {
        match reg & 3 {
            0 => {
                self.duty = v >> 6;
                self.env.write(v);
            }
            1 => {
                self.sweep_enabled = v & 0x80 != 0;
                self.sweep_period = (v >> 4) & 7;
                self.sweep_negate = v & 0x08 != 0;
                self.sweep_shift = v & 7;
                self.sweep_reload = true;
            }
            2 => self.period = (self.period & 0x700) | v as u16,
            _ => {
                self.period = (self.period & 0xFF) | ((v as u16 & 7) << 8);
                if self.enabled {
                    self.length = LENGTH_TABLE[(v >> 3) as usize];
                }
                self.step = 0;
                self.env.start = true;
            }
        }
    }
    fn target(&self) -> u16 {
        let delta = self.period >> self.sweep_shift;
        if self.sweep_negate {
            // Pulse 1 adds the ones' complement, pulse 2 the two's complement.
            self.period
                .wrapping_sub(delta)
                .wrapping_sub(if self.second { 0 } else { 1 })
        } else {
            self.period + delta
        }
    }
    fn muted(&self) -> bool {
        self.period < 8 || (!self.sweep_negate && self.target() > 0x7FF)
    }
    /// Clocked every APU cycle (every second CPU cycle).
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            self.step = (self.step + 1) & 7;
        } else {
            self.timer -= 1;
        }
    }
    fn clock_half(&mut self, halt: bool) {
        if !halt && self.length > 0 {
            self.length -= 1;
        }
        if self.sweep_divider == 0 && self.sweep_enabled && self.sweep_shift > 0 && !self.muted() {
            self.period = self.target() & 0x7FF;
        }
        if self.sweep_divider == 0 || self.sweep_reload {
            self.sweep_divider = self.sweep_period;
            self.sweep_reload = false;
        } else {
            self.sweep_divider -= 1;
        }
    }
    fn output(&self) -> u8 {
        if self.length == 0 || self.muted() || DUTY[self.duty as usize][self.step as usize] == 0 {
            0
        } else {
            self.env.output()
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Triangle {
    enabled: bool,
    control: bool,
    linear_reload_value: u8,
    linear: u8,
    linear_reload: bool,
    timer: u16,
    period: u16,
    length: u8,
    step: u8,
}

impl Triangle {
    fn write(&mut self, reg: u16, v: u8) {
        match reg & 3 {
            0 => {
                self.control = v & 0x80 != 0;
                self.linear_reload_value = v & 0x7F;
            }
            1 => {}
            2 => self.period = (self.period & 0x700) | v as u16,
            _ => {
                self.period = (self.period & 0xFF) | ((v as u16 & 7) << 8);
                if self.enabled {
                    self.length = LENGTH_TABLE[(v >> 3) as usize];
                }
                self.linear_reload = true;
            }
        }
    }
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            // Periods below 2 are ultrasonic; real hardware produces a
            // near-DC average there, so hold the step instead.
            if self.length > 0 && self.linear > 0 && self.period >= 2 {
                self.step = (self.step + 1) & 31;
            }
        } else {
            self.timer -= 1;
        }
    }
    fn clock_quarter(&mut self) {
        if self.linear_reload {
            self.linear = self.linear_reload_value;
        } else if self.linear > 0 {
            self.linear -= 1;
        }
        if !self.control {
            self.linear_reload = false;
        }
    }
    fn clock_half(&mut self) {
        if !self.control && self.length > 0 {
            self.length -= 1;
        }
    }
    fn output(&self) -> u8 {
        TRIANGLE[self.step as usize]
    }
}

#[derive(Debug, Clone)]
struct Noise {
    enabled: bool,
    halt: bool,
    env: Envelope,
    mode: bool,
    period: u16,
    timer: u16,
    shift: u16,
    length: u8,
}

impl Default for Noise {
    fn default() -> Noise {
        Noise {
            enabled: false,
            halt: false,
            env: Envelope::default(),
            mode: false,
            period: NOISE_PERIOD[0],
            timer: 0,
            shift: 1,
            length: 0,
        }
    }
}

impl Noise {
    fn write(&mut self, reg: u16, v: u8) {
        match reg & 3 {
            0 => {
                self.halt = v & 0x20 != 0;
                self.env.write(v);
            }
            1 => {}
            2 => {
                self.mode = v & 0x80 != 0;
                self.period = NOISE_PERIOD[(v & 0x0F) as usize];
            }
            _ => {
                if self.enabled {
                    self.length = LENGTH_TABLE[(v >> 3) as usize];
                }
                self.env.start = true;
            }
        }
    }
    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            let tap = if self.mode { 6 } else { 1 };
            let fb = (self.shift ^ (self.shift >> tap)) & 1;
            self.shift = (self.shift >> 1) | (fb << 14);
        } else {
            self.timer -= 1;
        }
    }
    fn output(&self) -> u8 {
        if self.length == 0 || self.shift & 1 != 0 {
            0
        } else {
            self.env.output()
        }
    }
}

/// First-order filter state (as used by NES emulators to model the
/// console's analog output stage).
#[derive(Debug, Clone, Default)]
struct OnePole {
    prev_in: f32,
    prev_out: f32,
}

/// The audio unit plus a resampler to `sample_rate`.
#[derive(Debug, Clone)]
pub struct Apu {
    pulse1: Pulse,
    pulse2: Pulse,
    triangle: Triangle,
    noise: Noise,
    five_step: bool,
    frame_cycle: u32,
    odd: bool,
    // resampling
    cycles_per_sample: f64,
    until_sample: f64,
    acc: f32,
    acc_n: u32,
    hp1: OnePole,
    hp2: OnePole,
    lp: OnePole,
    hp1_k: f32,
    hp2_k: f32,
    lp_k: f32,
    /// Channel mute mask: bit 0 pulse 1, 1 pulse 2, 2 triangle, 3 noise.
    pub mute: u8,
}

impl Apu {
    pub fn new(sample_rate: u32) -> Apu {
        let sr = sample_rate.max(8000) as f32;
        let hp = |fc: f32| {
            let rc = 1.0 / (2.0 * std::f32::consts::PI * fc);
            rc / (rc + 1.0 / sr)
        };
        let lp = |fc: f32| {
            let rc = 1.0 / (2.0 * std::f32::consts::PI * fc);
            let dt = 1.0 / sr;
            dt / (rc + dt)
        };
        let mut apu = Apu {
            pulse1: Pulse::default(),
            pulse2: Pulse {
                second: true,
                ..Pulse::default()
            },
            triangle: Triangle::default(),
            noise: Noise::default(),
            five_step: false,
            frame_cycle: 0,
            odd: false,
            cycles_per_sample: CPU_HZ / sample_rate.max(8000) as f64,
            until_sample: CPU_HZ / sample_rate.max(8000) as f64,
            acc: 0.0,
            acc_n: 0,
            hp1: OnePole::default(),
            hp2: OnePole::default(),
            lp: OnePole::default(),
            hp1_k: hp(90.0),
            hp2_k: hp(440.0),
            lp_k: lp(14_000.0),
            mute: 0,
        };
        // Start the high-pass at the idle level (the triangle rests at
        // step 0 = 15) so there is no click at power-on.
        apu.hp1.prev_in = apu.mix();
        apu
    }

    /// CPU write to $4000-$4017.
    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x4000..=0x4003 => self.pulse1.write(addr, v),
            0x4004..=0x4007 => self.pulse2.write(addr, v),
            0x4008..=0x400B => self.triangle.write(addr, v),
            0x400C..=0x400F => self.noise.write(addr, v),
            0x4015 => {
                self.pulse1.enabled = v & 1 != 0;
                self.pulse2.enabled = v & 2 != 0;
                self.triangle.enabled = v & 4 != 0;
                self.noise.enabled = v & 8 != 0;
                if !self.pulse1.enabled {
                    self.pulse1.length = 0;
                }
                if !self.pulse2.enabled {
                    self.pulse2.length = 0;
                }
                if !self.triangle.enabled {
                    self.triangle.length = 0;
                }
                if !self.noise.enabled {
                    self.noise.length = 0;
                }
            }
            0x4017 => {
                self.five_step = v & 0x80 != 0;
                self.frame_cycle = 0;
                if self.five_step {
                    self.quarter();
                    self.half();
                }
            }
            _ => {}
        }
    }

    /// CPU read of $4015 (length counter status).
    pub fn status(&self) -> u8 {
        [
            self.pulse1.length,
            self.pulse2.length,
            self.triangle.length,
            self.noise.length,
        ]
        .iter()
        .enumerate()
        .fold(0, |acc, (i, &len)| acc | (((len > 0) as u8) << i))
    }

    fn quarter(&mut self) {
        self.pulse1.env.clock();
        self.pulse2.env.clock();
        self.noise.env.clock();
        self.triangle.clock_quarter();
    }

    fn half(&mut self) {
        let h1 = self.pulse1.env.loop_;
        let h2 = self.pulse2.env.loop_;
        self.pulse1.clock_half(h1);
        self.pulse2.clock_half(h2);
        self.triangle.clock_half();
        if !self.noise.halt && self.noise.length > 0 {
            self.noise.length -= 1;
        }
    }

    fn mix(&self) -> f32 {
        let on = |bit: u8, v: u8| if self.mute & (1 << bit) != 0 { 0 } else { v };
        let p = on(0, self.pulse1.output()) as f32 + on(1, self.pulse2.output()) as f32;
        let t = on(2, self.triangle.output()) as f32;
        let n = on(3, self.noise.output()) as f32;
        let pulse = if p == 0.0 {
            0.0
        } else {
            95.88 / (8128.0 / p + 100.0)
        };
        let tnd_in = t / 8227.0 + n / 12241.0;
        let tnd = if tnd_in == 0.0 {
            0.0
        } else {
            159.79 / (1.0 / tnd_in + 100.0)
        };
        pulse + tnd
    }

    /// Run the APU for `cycles` CPU cycles, appending output samples
    /// (roughly -1..1) to `out`.
    pub fn run(&mut self, cycles: u32, out: &mut Vec<f32>) {
        for _ in 0..cycles {
            self.triangle.clock_timer();
            self.odd = !self.odd;
            if self.odd {
                self.pulse1.clock_timer();
                self.pulse2.clock_timer();
                self.noise.clock_timer();
            }
            self.frame_cycle += 1;
            match (self.five_step, self.frame_cycle) {
                (_, 7457) | (_, 22371) => self.quarter(),
                (_, 14913) => {
                    self.quarter();
                    self.half();
                }
                (false, 29829) => {
                    self.quarter();
                    self.half();
                    self.frame_cycle = 0;
                }
                (true, 37281) => {
                    self.quarter();
                    self.half();
                    self.frame_cycle = 0;
                }
                _ => {}
            }
            self.acc += self.mix();
            self.acc_n += 1;
            self.until_sample -= 1.0;
            if self.until_sample <= 0.0 {
                self.until_sample += self.cycles_per_sample;
                let x = self.acc / self.acc_n as f32;
                self.acc = 0.0;
                self.acc_n = 0;
                out.push(self.filter(x));
            }
        }
    }

    fn filter(&mut self, x: f32) -> f32 {
        let hp = |f: &mut OnePole, k: f32, x: f32| {
            let y = k * (f.prev_out + x - f.prev_in);
            f.prev_in = x;
            f.prev_out = y;
            y
        };
        let a = hp(&mut self.hp1, self.hp1_k, x);
        let b = hp(&mut self.hp2, self.hp2_k, a);
        let y = self.lp.prev_out + self.lp_k * (b - self.lp.prev_out);
        self.lp.prev_out = y;
        // The mixer peaks near 1.0 with every channel at full volume; the
        // filtered signal swings about half of that either way.
        (y * 1.6).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zero_crossings(s: &[f32]) -> usize {
        s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn silent_until_enabled() {
        let mut apu = Apu::new(44_100);
        let mut out = Vec::new();
        apu.write(0x4000, 0xBF);
        apu.write(0x4002, 0xFD);
        apu.write(0x4003, 0x08); // length written while disabled: ignored
        apu.run(30_000, &mut out);
        assert!(out.iter().all(|&s| s.abs() < 1e-6));
    }

    #[test]
    fn pulse_pitch() {
        // period 253 -> f = CPU / (16 * 254) = 440.4 Hz
        let mut apu = Apu::new(44_100);
        apu.write(0x4015, 0x01);
        apu.write(0x4000, 0xBF); // duty 50%, halt, constant volume 15
        apu.write(0x4002, 253);
        apu.write(0x4003, 0x08);
        let mut out = Vec::new();
        apu.run(CPU_HZ as u32, &mut out);
        assert!((44_000..=44_200).contains(&out.len()), "{}", out.len());
        let f = zero_crossings(&out[4410..]) as f64 / 0.9;
        assert!((f - 440.4).abs() < 3.0, "measured {f} Hz");
        assert_eq!(apu.status() & 1, 1);
    }

    #[test]
    fn triangle_pitch_and_length_counter() {
        // triangle: f = CPU / (32 * (p + 1)); p = 126 -> 440.4 Hz
        let mut apu = Apu::new(48_000);
        apu.write(0x4015, 0x04);
        apu.write(0x4008, 0xFF);
        apu.write(0x400A, 126);
        apu.write(0x400B, 0x08);
        let mut out = Vec::new();
        apu.run(CPU_HZ as u32 / 2, &mut out);
        let f = zero_crossings(&out[4800..]) as f64 / (out[4800..].len() as f64 / 48_000.0);
        assert!((f - 440.4).abs() < 3.0, "measured {f} Hz");
        // Without halt, a length of 10 half-frames runs out in ~1/12 s.
        apu.write(0x4008, 0x7F);
        apu.write(0x400B, 0x00); // length index 0 = 10
        out.clear();
        apu.run(CPU_HZ as u32 / 5, &mut out);
        assert_eq!(apu.status() & 4, 0);
    }

    #[test]
    fn disabling_clears_length() {
        let mut apu = Apu::new(44_100);
        apu.write(0x4015, 0x0F);
        apu.write(0x400C, 0x3F);
        apu.write(0x400F, 0x08);
        assert_eq!(apu.status() & 8, 8);
        apu.write(0x4015, 0x00);
        assert_eq!(apu.status(), 0);
    }
}
