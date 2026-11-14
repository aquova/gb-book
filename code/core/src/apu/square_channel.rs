use crate::utils::*;

const NRX0: u16 = 0;
const NRX1: u16 = 1;
const NRX2: u16 = 2;
const NRX3: u16 = 3;
const NRX4: u16 = 4;

const DATA_LEN: usize = (NRX4 - NRX0 + 1) as usize;

const NRX0_DIR_BIT: u8 = 3;
const NRX2_ENV_DIR_BIT: u8 = 3;
const NRX4_TRIGGER_BIT: u8 = 7;
const NRX4_LEN_ENABLE_BIT: u8 = 6;

const DUTY_BITS: [u8; 4] = [
    0b1000_0000, // 12.5%
    0b1000_0001, // 25%
    0b1110_0001, // 50%
    0b0111_1110  // 75%
];

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    sweep_supported: bool,
    enabled: bool,
    data: [u8; DATA_LEN],
    freq_timer: u16,
    duty_pos: u8,
    length_timer: u8,
    period: u16,
    shadow_period: u16,
    env_timer: u8,
    volume: u8,
    sweep_enabled: bool,
    sweep_timer: u8,
}

impl SquareChannel {
    pub fn new(base: u16, sweep_supported: bool) -> Self {
        Self {
            base,
            sweep_supported,
            enabled: false,
            data: [0; DATA_LEN],
            freq_timer: 2048,
            duty_pos: 0,
            length_timer: 0,
            period: 0,
            shadow_period: 0,
            env_timer: 0,
            volume: 0,
            sweep_enabled: false,
            sweep_timer: 0,
        }
    }

    pub fn update_freq(&mut self) {
        self.freq_timer -= 1;
        if self.freq_timer == 0 {
            self.freq_timer = 2048 - self.period;
            self.duty_pos = (self.duty_pos + 1) % 8;
        }
    }

    pub fn update_length(&mut self) {
        if self.data[NRX4 as usize].get_bit(NRX4_LEN_ENABLE_BIT) {
            if self.length_timer > 0 {
                self.length_timer -= 1;
                if self.length_timer == 0 {
                    self.enabled = false;
                }
            }
        }
    }

    pub fn update_sweep(&mut self) {
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }

        if self.sweep_timer == 0 {
            let sweep_period = (self.data[NRX0 as usize] & 0x70) >> 4;
            if sweep_period > 0 {
                self.sweep_timer = sweep_period;
            } else {
                self.sweep_timer = 8;
            }

            if self.sweep_enabled && sweep_period > 0 {
                let new_period = self.calc_period();

                if new_period <= 2047 && (self.data[NRX0 as usize] & 0x7) > 0 {
                    self.period = new_period;
                    self.shadow_period = new_period;
                    self.calc_period();

                    // Also need to store the new_period into the data array
                    self.data[NRX3 as usize] = new_period as u8;
                    self.data[NRX4 as usize] &= 0xF8;
                    self.data[NRX4 as usize] |= ((new_period >> 8) & 0x7) as u8;
                }
            }
        }
    }

    pub fn update_envelope(&mut self) {
        let envelope_pace = self.data[NRX2 as usize] & 0x7;
        if envelope_pace != 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }

            if self.env_timer == 0 {
                let is_upwards = self.data[NRX2 as usize].get_bit(NRX2_ENV_DIR_BIT);
                self.env_timer = envelope_pace;
                if self.volume < 0xF && is_upwards {
                    self.volume += 1;
                } else if self.volume > 0 && !is_upwards {
                    self.volume -= 1;
                }
            }
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize]
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NRX2 => {
                // Clearing highest five bits of NR12 completely disables the DAC
                if val & 0xF8 == 0 {
                    self.enabled = false;
                }
            },
            NRX3 => {
                self.set_period();
            },
            NRX4 => {
                self.set_period();
                if val.get_bit(NRX4_TRIGGER_BIT) {
                    self.trigger();
                }
            },
            _ => {}
        }
    }

    fn calc_period(&mut self) -> u16 {
        let mut new_period = self.shadow_period >> (self.data[NRX0 as usize] & 0x7);
        if self.data[NRX0 as usize].get_bit(NRX0_DIR_BIT) {
            new_period = self.shadow_period - new_period;
        } else {
            new_period = self.shadow_period + new_period;
        }

        if new_period > 2047 {
            self.enabled = false;
        }

        new_period
    }

    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let duty_pattern = (self.data[NRX1 as usize] & 0xC0) >> 6;
        let digital = if DUTY_BITS[duty_pattern as usize].get_bit(self.duty_pos) { self.volume } else { 0 };
        (digital as f32 / 7.5) - 1.0
    }

    pub fn is_enabled(&self) -> u8 {
        if self.enabled { 1 } else { 0 }
    }

    fn set_period(&mut self) {
        self.period = ((self.data[NRX4 as usize] as u16 & 0x7) << 8) | self.data[NRX3 as usize] as u16;
    }

    fn trigger(&mut self) {
        if self.data[NRX2 as usize] & 0xF8 == 0 {
            return;
        }
        self.enabled = true;
        self.length_timer = 64 - (self.data[NRX1 as usize] & 0x3F);
        self.freq_timer = 2048 - self.period;
        self.env_timer = self.data[NRX2 as usize] & 0x7;
        self.volume = (self.data[NRX2 as usize] & 0xF0) >> 4;

        if self.sweep_supported {
            let sweep_period = (self.data[NRX0 as usize] & 0x70) >> 4;
            let sweep_shift = self.data[NRX0 as usize] & 0x07;
            self.shadow_period = self.period;
            self.sweep_timer = if sweep_period > 0 { sweep_period } else { 8 };
            self.sweep_enabled = sweep_period > 0 || sweep_shift > 0;
            if sweep_shift > 0 {
                self.calc_period(); // Just an overflow check
            }
        }
    }
}
