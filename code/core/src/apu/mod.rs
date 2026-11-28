use std::mem::take;

use crate::utils::*;

mod square_channel;
mod wave_channel;
mod noise_channel;

use square_channel::*;
use wave_channel::*;
use noise_channel::*;

pub const ARAM_START: u16 = 0xFF10;
pub const ARAM_STOP: u16 = 0xFF3F;

const CHAN1_START: u16 = 0xFF10;
const CHAN1_STOP: u16 = 0xFF14;

const CHAN2_START: u16 = 0xFF15;
const CHAN2_STOP: u16 = 0xFF19;

const MASTER_CONTROL_START: u16 = 0xFF24;
const MASTER_CONTROL_STOP: u16 = 0xFF26;
const MASTER_CONTROL_SIZE: usize = (MASTER_CONTROL_STOP - MASTER_CONTROL_START + 1) as usize;

const UNUSED_START: u16 = 0xFF27;
const UNUSED_STOP: u16 = 0xFF2F;

const NR50: u16 = 0xFF24;
const NR51: u16 = 0xFF25;
const NR52: u16 = 0xFF26;

const NR51_CH4_LEFT_BIT: u8 = 7;
const NR51_CH3_LEFT_BIT: u8 = 6;
const NR51_CH2_LEFT_BIT: u8 = 5;
const NR51_CH1_LEFT_BIT: u8 = 4;
const NR51_CH4_RIGHT_BIT: u8 = 3;
const NR51_CH3_RIGHT_BIT: u8 = 2;
const NR51_CH2_RIGHT_BIT: u8 = 1;
const NR51_CH1_RIGHT_BIT: u8 = 0;

const NR52_MASTER_ENABLE_BIT: u8 = 7;

const CYCLES_PER_SECOND: f32 = 1048576.0; // Global M-cycles per second (2^20)
const CYCLES_PER_SAMPLE: f32 = CYCLES_PER_SECOND / SAMPLES_PER_SEC;
const CYCLES_PER_FRAME_SEQ: u16 = 2048;

pub struct Apu {
    master_enabled: bool,
    ram: [u8; MASTER_CONTROL_SIZE],
    audio_buffer: Vec<f32>,
    sample_counter: f32,
    frame_seq: u8,
    frame_seq_helper: u16,
    channel1: SquareChannel,
    channel2: SquareChannel,
    channel3: WaveChannel,
    channel4: NoiseChannel,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            master_enabled: true,
            ram: [0; MASTER_CONTROL_SIZE],
            audio_buffer: Vec::new(),
            sample_counter: 0.0,
            frame_seq: 0,
            frame_seq_helper: 0,
            channel1: SquareChannel::new(CHAN1_START, true),
            channel2: SquareChannel::new(CHAN2_START, false),
            channel3: WaveChannel::new(),
            channel4: NoiseChannel::new(),
        }
    }

    pub fn update(&mut self, cycles: u8) {
        for _ in 0..cycles {
            self.frame_seq_helper += 1;
            if self.frame_seq_helper == CYCLES_PER_FRAME_SEQ {
                self.frame_seq_helper = 0;
                self.frame_seq = (self.frame_seq + 1) % 8;
                if self.frame_seq % 2 == 0 {
                    self.channel1.update_length();
                    self.channel2.update_length();
                    self.channel3.update_length();
                    self.channel4.update_length();
                }

                if self.frame_seq % 4 == 2 {
                    self.channel1.update_sweep();
                }

                if self.frame_seq == 7 {
                    self.channel1.update_envelope();
                    self.channel2.update_envelope();
                    self.channel4.update_envelope();
                }
            }
            self.channel1.update_period();
            self.channel2.update_period();
            // The Wave Channel runs at 2x the M-cycle clock speed
            for _ in 0..2 {
                self.channel3.update_period();
            }
            // The Noise Channel runs at 4x the M-cycle clock speed
            for _ in 0..4 {
                self.channel4.update_period();
            }

            self.sample_counter += 1.0;
            if self.sample_counter > CYCLES_PER_SAMPLE {
                self.sample_counter -= CYCLES_PER_SAMPLE;
                self.mix_samples();
            }
        }
    }

    pub fn take_buffer(&mut self) -> Vec<f32> {
        take(&mut self.audio_buffer)
    }

    pub fn read_u8(&self, addr: u16) -> u8 {
        match addr {
            CHAN1_START..=CHAN1_STOP => {
                self.channel1.read(addr)
            },
            CHAN2_START..=CHAN2_STOP => {
                self.channel2.read(addr)
            },
            CHAN3_START..=CHAN3_STOP => {
                self.channel3.read(addr)
            },
            CHAN4_START..=CHAN4_STOP => {
                self.channel4.read(addr)
            },
            NR52 => {
                0x70 |
                if self.master_enabled { 0x80 } else { 0 } |
                self.channel4.is_enabled() << 3 |
                self.channel3.is_enabled() << 2 |
                self.channel2.is_enabled() << 1 |
                self.channel1.is_enabled()
            },
            WAVE_PATTERN_START..=WAVE_PATTERN_STOP => {
                self.channel3.read_wave(addr)
            },
            UNUSED_START..=UNUSED_STOP => {
                0xFF
            },
            _ => {
                let relative_addr = addr - MASTER_CONTROL_START;
                self.ram[relative_addr as usize]
            }
        }
    }

    pub fn write_u8(&mut self, addr: u16, val: u8) {
        if !self.master_enabled && addr != NR52 && !(WAVE_PATTERN_START..=WAVE_PATTERN_STOP).contains(&addr) {
            return;
        }

        match addr {
            CHAN1_START..=CHAN1_STOP => {
                self.channel1.write(addr, val);
            },
            CHAN2_START..=CHAN2_STOP => {
                self.channel2.write(addr, val);
            },
            CHAN3_START..=CHAN3_STOP => {
                self.channel3.write(addr, val);
            },
            CHAN4_START..=CHAN4_STOP => {
                self.channel4.write(addr, val);
            },
            NR52 => {
                if val.get_bit(NR52_MASTER_ENABLE_BIT) {
                    if !self.master_enabled {
                        self.frame_seq = 7;
                        self.frame_seq_helper = 0;
                    }
                    self.master_enabled = true;
                } else {
                    self.disable_apu();
                }
            },
            WAVE_PATTERN_START..=WAVE_PATTERN_STOP => {
                self.channel3.write_wave(addr, val);
            },
            UNUSED_START..=UNUSED_STOP => {},
            _ => {
                let relative_addr = addr - MASTER_CONTROL_START;
                self.ram[relative_addr as usize] = val;
            }
        }
    }

    fn disable_apu(&mut self) {
        for addr in 0xFF10..=0xFF25 {
            self.write_u8(addr, 0);
        }
        self.master_enabled = false;
    }

    fn mix_samples(&mut self) {
        if !self.master_enabled {
            self.audio_buffer.push(0.0);
            self.audio_buffer.push(0.0);
            return;
        }

        let chan1 = self.channel1.get_sample();
        let chan2 = self.channel2.get_sample();
        let chan3 = self.channel3.get_sample();
        let chan4 = self.channel4.get_sample();

        let mut left = 0.0;
        let mut right = 0.0;
        let nr51 = self.ram[(NR51 - MASTER_CONTROL_START) as usize];

        if nr51.get_bit(NR51_CH1_LEFT_BIT) { left += chan1; }
        if nr51.get_bit(NR51_CH1_RIGHT_BIT) { right += chan1; }
        if nr51.get_bit(NR51_CH2_LEFT_BIT) { left += chan2; }
        if nr51.get_bit(NR51_CH2_RIGHT_BIT) { right += chan2; }
        if nr51.get_bit(NR51_CH3_LEFT_BIT) { left += chan3; }
        if nr51.get_bit(NR51_CH3_RIGHT_BIT) { right += chan3; }
        if nr51.get_bit(NR51_CH4_LEFT_BIT) { left += chan4; }
        if nr51.get_bit(NR51_CH4_RIGHT_BIT) { right += chan4; }

        left /= 4.0;
        right /= 4.0;

        let left_scale = (self.ram[(NR50 - MASTER_CONTROL_START) as usize] & 0x70) >> 4;
        let right_scale = self.ram[(NR50 - MASTER_CONTROL_START) as usize] & 0x07;

        self.audio_buffer.push(left * (left_scale + 1) as f32 * 0.125);
        self.audio_buffer.push(right * (right_scale + 1) as f32 * 0.125);
    }
}
