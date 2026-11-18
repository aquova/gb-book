use crate::utils::*;

pub const CHAN4_START: u16 = 0xFF1F;
pub const CHAN4_STOP: u16 = 0xFF23;
const DATA_LEN: usize = (CHAN4_STOP - CHAN4_START + 1) as usize;

const NR41: u16 = 0xFF20 - CHAN4_START;
const NR42: u16 = 0xFF21 - CHAN4_START;
const NR43: u16 = 0xFF22 - CHAN4_START;
const NR44: u16 = 0xFF23 - CHAN4_START;

const NR42_ENV_DIR_BIT: u8 = 3;
const NR43_LFSR_WIDTH_BIT: u8 = 3;
const NR44_TRIGGER_BIT: u8 = 7;
const NR44_LEN_ENABLE_BIT: u8 = 6;

const NR41_LEN_MASK: u8 = 0x3F;
const MAX_LENGTH: u8 = 64;

#[derive(Copy, Clone)]
pub struct NoiseChannel {
    enabled: bool,
    data: [u8; DATA_LEN],
    period_timer: u32,
    length_timer: u8,
    env_timer: u8,
    volume: u8,
    lfsr: u16,
}

impl NoiseChannel {
    pub fn new() -> Self {
        Self {
            enabled: false,
            data: [0; DATA_LEN],
            period_timer: 2048,
            length_timer: 0,
            env_timer: 0,
            volume: 0,
            lfsr: 0,
        }
    }

    pub fn update_period(&mut self) {
        self.period_timer -= 1;
        if self.period_timer == 0 {
            self.period_timer = self.get_period();

            // If the shift is very large, hardware ignores it
            if self.data[NR43 as usize] >> 4 >= 14 {
                return;
            }

            let xor = (self.lfsr & 1) ^ ((self.lfsr & 0x2) >> 1);
            self.lfsr = (self.lfsr >> 1) | (xor << 14);

            if self.data[NR43 as usize].get_bit(NR43_LFSR_WIDTH_BIT) {
                self.lfsr &= !(1 << 6);
                self.lfsr |= xor << 6;
            }
        }
    }

    pub fn update_length(&mut self) {
        if self.data[NR44 as usize].get_bit(NR44_LEN_ENABLE_BIT) {
            if self.length_timer > 0 {
                self.length_timer -= 1;
                if self.length_timer == 0 {
                    self.enabled = false;
                }
            }
        }
    }

    pub fn update_envelope(&mut self) {
        let envelope_pace = self.data[NR42 as usize] & 0x7;
        if envelope_pace != 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }

            if self.env_timer == 0 {
                let is_upwards = self.data[NR42 as usize].get_bit(NR42_ENV_DIR_BIT);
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
        let relative_addr = addr - CHAN4_START;
        self.data[relative_addr as usize]
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - CHAN4_START;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NR41 => {
                self.length_timer = MAX_LENGTH - (val & NR41_LEN_MASK);
            },
            NR42 => {
                // Clearing highest five bits of NR42 completely disables the DAC
                if val & 0xF8 == 0 {
                    self.enabled = false;
                }
            },
            NR44 => {
                if val.get_bit(NR44_TRIGGER_BIT) {
                    self.trigger();
                }
            },
            _ => {}
        }
    }

    fn get_period(&self) -> u32 {
        let raw_divisor = self.data[NR43 as usize] & 0x7;
        let divisor = if raw_divisor > 0 { raw_divisor << 4 } else { 8 };
        let shift_amount = (self.data[NR43 as usize] & 0xF0) >> 4;
        (divisor as u32) << shift_amount
    }

    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let digital = if self.lfsr & 1 == 0 { self.volume } else { 0 };
        (digital as f32 / 7.5) - 1.0
    }

    pub fn is_enabled(&self) -> u8 {
        if self.enabled { 1 } else { 0 }
    }

    fn trigger(&mut self) {
        if self.data[NR42 as usize] & 0xF8 == 0 {
            return;
        }
        self.enabled = true;
        if self.length_timer == 0 {
            self.length_timer = MAX_LENGTH;
        }
        self.period_timer = self.get_period();
        self.env_timer = self.data[NR42 as usize] & 0x7;
        self.volume = (self.data[NR42 as usize] & 0xF0) >> 4;
        self.lfsr = 0x7FFF;
    }
}
