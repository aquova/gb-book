use crate::utils::*;

pub const CHAN3_START: u16 = 0xFF1A;
pub const CHAN3_STOP: u16 = 0xFF1E;
const DATA_LEN: usize = (CHAN3_STOP - CHAN3_START + 1) as usize;

const NR30: u16 = 0xFF1A - CHAN3_START;
const NR31: u16 = 0xFF1B - CHAN3_START;
const NR32: u16 = 0xFF1C - CHAN3_START;
const NR33: u16 = 0xFF1D - CHAN3_START;
const NR34: u16 = 0xFF1E - CHAN3_START;

pub const WAVE_PATTERN_START: u16 = 0xFF30;
pub const WAVE_PATTERN_STOP: u16 = 0xFF3F;
const WAVE_PATTERN_LEN: usize = (WAVE_PATTERN_STOP - WAVE_PATTERN_START + 1) as usize;

const NR30_DAC_ENABLE_BIT: u8 = 7;
const NR34_TRIGGER_BIT: u8 = 7;
const NR34_LEN_ENABLE_BIT: u8 = 6;

const MAX_PERIOD: u16 = 2048;
const MAX_LENGTH: u16 = 256;

const VOLUME_SHIFT_LOOKUP: [u8; 4] = [ 4, 0, 1, 2 ];

#[derive(Copy, Clone)]
pub struct WaveChannel {
    enabled: bool,
    data: [u8; DATA_LEN],
    wave_data: [u8; WAVE_PATTERN_LEN],
    wave_idx: u16,
    wave_high_nibble: bool,
    period_timer: u16,
    length_timer: u16,
    period: u16,
    volume: u8,
}

impl WaveChannel {
    pub fn new() -> Self {
        Self {
            enabled: false,
            data: [0; DATA_LEN],
            wave_data: [0; WAVE_PATTERN_LEN],
            wave_idx: 0,
            wave_high_nibble: true,
            period_timer: MAX_PERIOD,
            length_timer: 0,
            period: 0,
            volume: 0,
        }
    }

    pub fn update_period(&mut self) {
        self.period_timer -= 1;
        if self.period_timer == 0 {
            self.period_timer = MAX_PERIOD - self.period;
            if !self.wave_high_nibble {
                self.wave_idx = (self.wave_idx + 1) % WAVE_PATTERN_LEN as u16;
            }
            self.wave_high_nibble = !self.wave_high_nibble;
        }
    }

    pub fn update_length(&mut self) {
        if self.data[NR34 as usize].get_bit(NR34_LEN_ENABLE_BIT) {
            if self.length_timer > 0 {
                self.length_timer -= 1;
                if self.length_timer == 0 {
                    self.enabled = false;
                }
            }
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        let relative_addr = addr - CHAN3_START;
        self.data[relative_addr as usize]
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - CHAN3_START;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NR30 => {
                if !val.get_bit(NR30_DAC_ENABLE_BIT) {
                    self.enabled = false;
                }
            },
            NR31 => {
                self.length_timer = MAX_LENGTH - val as u16;
            },
            NR32 => {
                self.volume = (val & 0x60) >> 5;
            },
            NR33 => {
                self.set_period();
            },
            NR34 => {
                self.set_period();
                if val.get_bit(NR34_TRIGGER_BIT) {
                    self.trigger();
                }
            },
            _ => {}
        }
    }

    pub fn read_wave(&self, addr: u16) -> u8 {
        let relative_addr = addr - WAVE_PATTERN_START;
        self.wave_data[relative_addr as usize]
    }

    pub fn write_wave(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - WAVE_PATTERN_START;
        self.wave_data[relative_addr as usize] = val;
    }

    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let byte = self.wave_data[self.wave_idx as usize];
        let nibble = if self.wave_high_nibble { (byte & 0xF0) >> 4 } else { byte & 0x0F };
        let digital = nibble >> VOLUME_SHIFT_LOOKUP[self.volume as usize];
        (digital as f32 / 7.5) - 1.0
    }

    pub fn is_enabled(&self) -> u8 {
        if self.enabled { 1 } else { 0 }
    }

    fn set_period(&mut self) {
        self.period = ((self.data[NR34 as usize] as u16 & 0x7) << 8) | self.data[NR33 as usize] as u16;
    }

    fn trigger(&mut self) {
        if !self.data[NR30 as usize].get_bit(NR30_DAC_ENABLE_BIT) {
            return;
        }
        self.enabled = true;
        if self.length_timer == 0 {
            self.length_timer = MAX_LENGTH;
        }
        self.period_timer = MAX_PERIOD - self.period;
        self.wave_idx = 0;
        self.wave_high_nibble = true;
    }
}
