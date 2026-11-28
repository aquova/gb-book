# XLI. APU - Square Wave

[*Return to Index*](../README.md)

[*Previous Chapter*](40-apu-fundamentals.md)

As I mentioned in the previous chapter, each of the Game Boy's four audio channels consists of different behaviors and capabilities. While channels 3 and 4 are the only ones that can product arbitrary wave patterns or noise, respectively, channels 1 and 2 actually share a lot of characteristics between them. To that end, we're going to begin by created a shared `SquareChannel` class that will serve both our channel 1 and 2 implementation. All four channels actually share a lot of behavior, but for the sake of readability, these are the only two we're going to merge.

To begin, let's create a new file within our `apu` directory appropriately called `square_channel.rs`. We'll also go ahead and populate the basic layout of our new class, and let the APU module file know it exists.

```rust
// In apu/square_channel.rs

const NRX0: u16 = 0;
const NRX1: u16 = 1;
const NRX2: u16 = 2;
const NRX3: u16 = 3;
const NRX4: u16 = 4;

const DATA_LEN: usize = (NRX4 - NRX0 + 1) as usize;

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    data: [u8; DATA_LEN],
}

impl SquareChannel {
    pub fn new(base: u16) -> Self {
        Self {
            base,
            data: [0; DATA_LEN],
        }
    }
}
```

```rust
// In apu/mod.rs

// Unchanged code omitted

mod square_channel;

use square_channel::*;

const CHAN1_START: u16 = 0xFF10;
const CHAN1_STOP: u16 = 0xFF14;

const CHAN2_START: u16 = 0xFF15;
const CHAN2_STOP: u16 = 0xFF19;

pub struct Apu {
    ram: [u8; ARAM_SIZE],
    channel1: SquareChannel,
    channel2: SquareChannel,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ram: [0; ARAM_SIZE],
            channel1: SquareChannel::new(CHAN1_START),
            channel2: SquareChannel::new(CHAN2_START),
        }
    }
}
```

Most of this we've implemented a hundred times, so the only thing that presumably sticks out is this `base` member variable. As I said, we're going to share `SquareChannel` between our Channel 1 and 2 implementation, but there are a handful of difference between them. Most immediate is which RAM registers belong to each channel (NR1X vs NR2X, as mentioned in the previous chapter). To differentiate, we'll pass in the memory address for the first register in the group -- so NR10 or NR20 respectively -- then use our `NR` constants to find the appropriate offset.

We've also created a RAM array for these registers, so let's now create our usual access functions.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

impl SquareChannel {
    pub fn read(&self, addr: u16) -> u8 {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize]
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize] = val;
    }
}
```

Again, nothing too new here, although we do use our `base` variable to ensure that we are writing to the correct array slot even if we're Channel 1 or 2.

Time then for some new material. As stated, the square wave channel has five registers dedicated to it, which vary slightly between channel 1 and 2. I'm going to jump around a little bit, to begin with some of the more straight-forward ones to implement. To that end, let's start with `NRx3` `NRx4`, which does the same thing for both channels, namely sets the period value.

What is a period value? Well, as we discussed last chapter, the period determines how often the waveform changes, which in turn determines the pitch of the sound that is produced. We need some way to set the period for our wave, to tell it "you've spent enough time at this position, time to swap to the next one". Perhaps not surprisingly, the Game Boy designers decided to handle this with a simple timer. These registers will set the initial value of the period timer. With each tick of the APU, this timer will decrease until hitting zero, triggering our sound to move on to the next sample (TODO: need to talk about samples prior to this point). The initial value of the period timer is stored in 11 bits (eight in `NRx3`, three in `NRx4`) meaning that it has a maximum value of 2<sup>11</sup>, or 2048.

To implement this, we'll need to store two new variables. The first is a `period` value, which is constructed from 11 bits of `NRx3` and `NRx4`, as well as a `period_timer`, which ticks down whenever it is updated, which we will create an `update_period` function to handle. We'll also be constructing this `period` value in several places, so let's make a utility function to handle that for us.

TODO: Perhaps a diagram of the NRX4 byte. I forget how I did that in previous chapters

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const NRX0: u16 = 0;
const NRX1: u16 = 1;
const NRX2: u16 = 2;
const NRX3: u16 = 3;
const NRX4: u16 = 4;

const DATA_LEN: usize = (NRX4 - NRX0 + 1) as usize;

const NRX4_PERIOD_MASK: u16 = 0x7;

const MAX_PERIOD: u16 = 2048;

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    data: [u8; DATA_LEN],
    period_timer: u16,
    period: u16,
}

impl SquareChannel {
    pub fn new(base: u16) -> Self {
        Self {
            base,
            data: [0; DATA_LEN],
            period_timer: MAX_PERIOD,
            period: 0,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NRX3 => {
                self.set_period();
            },
            NRX4 => {
                self.set_period();
            },
            _ => {}
        }
    }

    pub fn update_period(&mut self) {
        self.period_timer -= 1;
        if self.period_timer == 0 {
            self.period_timer = MAX_PERIOD - self.period;
        }
    }

    fn set_period(&mut self) {
        self.period = ((self.data[NRX4 as usize] as u16 & NRX4_PERIOD_MASK) << 8) | self.data[NRX3 as usize] as u16;
    }
}
```

Let's go over the changes we just made one by one. We added the `period_timer` value, which gets decremented every time `update_period` is called. When it times out by reaching zero, we set it based on value stored in our other new variable, `period`. That `period` value is stored in the 11 bits crossing between `NRX3` and `NRX4` -- which, just to make clear, refers to `NR13` and `NR14` for Channel 1 and `NR23` and `NR24` for Channel 2. I use the 'X' abbreviation since this is going to be a shared file. The value in `NRX4` needs to be masked and then shifted before it can be merged in with `NRX3` to make the full value. This value would change anytime `NRX3` or `NRX4` is written to, which is exactly where `set_period` is called. Note that the value stored isn't exactly the period value, it's the offset from the maximum value, which is a little unintuitive, so I wanted to call it out. We don't need to change our `read` function at all (and we won't even in the final version), as that's just there for CPU operations to have access to.

### Duty Cycles

There is one final change that needs to be made to our `update_period` function. I mentioned that when the period timer runs out, it gets reset and the channel should advance to the next sample in the wave. The obvious question then is... what wave? What sample? This is directly related to what the channel is outputting, but we haven't examined how it works yet. None of the registers we've discussed say anything about where the output is stored, or how the waveform itself is defined. This is by design, as the square wave channels don't have a custom defined wave, but instead use pre-defined "duty cycles".

The duty cycles are essentially a lookup table which determines what percentage of each wave the value should be high or low. Recall that a square wave only exists between a 'high' or 'low' state, meaning that the wave can be represented by a string of bits. These bits determine the shape of the wave itself, which if determines the timbre or instrument sound that is produced. Every time the period timer rolls over, we move to the next point in the defined wave.

There are four duty cycles the developer can choose from, each with a different percentage of high against low. 12.5%, 25%, 50%, and finally 75%. This means that if a developer has chosen to use the 25% waveform, it needs to remain on for 25% of the time, then off for 75%, then repeat.

TODO: Duty cycle diagram

There are a few ways to implement this, but I'm going to store these percentages as `u8` values. We can then keep a pointer to which is the active bit, and use our `get_bit` utility to determine whether the wave should be high or not at the current index. That will be handled in our output function, which we'll get to in a moment, but first let's set up the table and add the index.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const DUTY_BITS: [u8; 4] = [
    0b1000_0000, // 12.5%
    0b1000_0001, // 25%
    0b1110_0001, // 50%
    0b0111_1110  // 75%
];

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    data: [u8; DATA_LEN],
    period_timer: u16,
    period: u16,
    duty_pos: u8,
}

impl SquareChannel {
    pub fn new(base: u16) -> Self {
        Self {
            base,
            data: [0; DATA_LEN],
            period_timer: MAX_PERIOD,
            period: 0,
            duty_pos: 0,
        }
    }

    pub fn update_period(&mut self) {
        self.period_timer -= 1;
        if self.period_timer == 0 {
            self.period_timer = MAX_PERIOD - self.period;
            self.duty_pos = (self.duty_pos + 1) % 8;
        }
    }
}
```

The bitfields in `DUTY_BITS` might not be in the order you would expect. All that really matters is that they remain on -- consecutively -- for the percentage indicated. However, you do want the starting on bit to be aligned with each other, otherwise some notes might sound delayed from others. The 75% entry too is odd, as it doesn't align with the others as its the inverse of the 25% entry. Going into why that is what sounds correct goes further into music theory than the scope of this guide is going to cover, you'll need to talk to your local musician.

The new `duty_pos` variable is just a bit index, so it ranges from 0 to 7. Note that this is not the active value in the `DUTY_BITS` table. The `DUTY_BITS` can be thought of a 2D array, where our `duty_pos` is pointing at the current column. To determine the row, we'll need to look at another one of our registers, namely the `NRX1` register.

The two highest bits of `NRX1` store the duty value. As it's two bits, it can range from 0 to 3, and serves as the row index of our `DUTY_BITS` array. This is directly related to the output value of the channel, so we'll need to create a new function that our APU can call.

This output function, which we'll call `get_sample`, will be called from the APU and will form the basis of what is passed up to our frontends to be played out the user's speakers. Each of the channels will have their own version of the function, and for the `SquareChannel` object, it will be gathered from our `DUTY_BITS` table, with a little twist. As mentioned, speakers are analog devices, so this function is the threshold between our digital data and the analog output. Therefore, it needs to return not an integer, but a fractional `f32` value. This function will undergo further changes, but for now, this is enough to have a value to return.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

use crate::utils::*;

const NRX1_DUTY_MASK: u8 = 0xC0;

impl SquareChannel {
    pub fn get_sample(&self) -> f32 {
        let duty_pattern = (self.data[NRX1 as usize] & NRX1_DUTY_MASK) >> 6;
        let digital = if DUTY_BITS[duty_pattern as usize].get_bit(self.duty_pos) { 1 } else { 0 };
        digital as f32
    }
}
```

### Wave Length

Hang in there, this chapter is going to be a long one. Next thing we need to turn our attention to is the length timer. It's quite common for a developer to want to only play a sound effect for a limited amount of time, then to have it automatically turn itself off. The length timer is how this is done. We've implemented a few timers in our emulator previously, and this is another textbook example. We'll have a new `length_timer` variable that continuously ticks down, and once it reaches zero, we will disable the output of the channel with a new `enabled` variable. That variable also should be checked in our `get_sample` function, as if the channel is disabled, we shouldn't hear anything at all.

We'll discuss the finer points of this in the next chapter, but the period and length timers aren't updated at the same rate, so we need to have a dedicated `update_length` function separate from `update_period` to handle this difference.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const NRX1_LEN_MASK: u8 = 0x3F;
const NRX4_LEN_ENABLE_BIT: u8 = 6;

const MAX_LENGTH: u8 = 64;

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    enabled: bool,
    data: [u8; DATA_LEN],
    period_timer: u16,
    period: u16,
    duty_pos: u8,
    length_timer: u8,
}

impl SquareChannel {
    pub fn new(base: u16) -> Self {
        Self {
            base,
            enabled: false,
            data: [0; DATA_LEN],
            period_timer: MAX_PERIOD,
            period: 0,
            duty_pos: 0,
            length_timer: 0,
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

    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NRX1 => {
                self.length_timer = MAX_LENGTH - (val & NRX1_LEN_MASK);
            },
            NRX3 => {
                self.set_period();
            },
            NRX4 => {
                self.set_period();
            },
            _ => {}
        }
    }

    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let duty_pattern = (self.data[NRX1 as usize] & NRX1_DUTY_MASK) >> 6;
        let digital = if DUTY_BITS[duty_pattern as usize].get_bit(self.duty_pos) { 1 } else { 0 };
        digital as f32
    }
}
```

Just like the `period_timer` value, the `length_timer` is set when the `NRX1` register is written to. It is then decremented with every `update_length` call until it reaches zero, at which point the entire channel is disabled, which causes the output `get_sample` function to also always return 0.

### Triggering

"But wait", I hear you say, "if the channel is disabled when the length timer reaches zero, how is it ever turned back on again?" An excellent question reader, which brings us to another new behavior of our audio channel -- triggering. Triggering can be thought of as resetting the channel. When a particular bit in `NRX4` is set, the channel resets several of its values, including the period and length timers, re-enabling the channel, and a few other behaviors we haven't covered yet.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const NRX4_TRIGGER_BIT: u8 = 7;

impl SquareChannel {
    pub fn write(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - self.base;
        self.data[relative_addr as usize] = val;
        match relative_addr {
            NRX1 => {
                self.length_timer = MAX_LENGTH - (val & NRX1_LEN_MASK);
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

    fn trigger(&mut self) {
        self.enabled = true;
        if self.length_timer == 0 {
            self.length_timer = MAX_LENGTH;
        }
        self.period_timer = MAX_PERIOD - self.period;
    }
}
```

While resetting `enabled` and `period_timer` should resemble how they're set in other parts of the file, it should be noted that the `length_timer` is only set if it is already timed out at zero. This means that triggering will not reset an in-progress timer, only one that is inactive. This is not the extent of what the `trigger` function will handle, but that will require other systems to be set up first.

### Envelope

The final characteristic of our square wave channel implementation (for now) is what is known as the "envelope". For our purposes, the envelope is a region of time where the volume changes over time. The envelope can be defined to have a starting volume, the direction of change (increasing or decreasing), and the duration. In addition, the rate of volume change can be set.

To handle all this, we will create a new `update_envelope` function. Just like the period and length timers, updating the envelope happens at a different rate than the other two, requiring a distinct function.

There are a few things to handle here. Firstly is the variable rate of volume change. This is stored in the right-most three bits of `NRX2`. It determines how many ticks should pass between changing the volume. For example, if this value is set as 4, then the volume will only change every four calls of `update_envelope`. This again sounds like a good use of a timer.

The eventual goal is to modify the volume value, so I suppose we will need to store that somewhere. The envelope only slides the volume value, it is initially set when triggering, as is the initial value of the envelope timer.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const NRX2_VOLUME_MASK: u8 = 0xF0;
const NRX2_ENV_PACE_MASK: u8 = 0x7;

#[derive(Copy, Clone)]
pub struct SquareChannel {
    base: u16,
    sweep_supported: bool,
    enabled: bool,
    data: [u8; DATA_LEN],
    period_timer: u16,
    period: u16,
    duty_pos: u8,
    length_timer: u8,
    env_timer: u8,
    volume: u8,
}

impl SquareChannel {
    pub fn new(base: u16, sweep_supported: bool) -> Self {
        Self {
            base,
            sweep_supported,
            enabled: false,
            data: [0; DATA_LEN],
            period_timer: MAX_PERIOD,
            period: 0,
            duty_pos: 0,
            length_timer: 0,
            env_timer: 0,
            volume: 0,
        }
    }

    pub fn update_envelope(&mut self) {
        let envelope_pace = self.data[NRX2 as usize] & NRX2_ENV_PACE_MASK;
        if envelope_pace != 0 {
            if self.env_timer > 0 {
                self.env_timer -= 1;
            }

            if self.env_timer == 0 {
                // TODO: Update volume
            }
        }
    }

    fn trigger(&mut self) {
        self.enabled = true;
        if self.length_timer == 0 {
            self.length_timer = MAX_LENGTH;
        }
        self.period_timer = MAX_PERIOD - self.period;
        self.env_timer = self.data[NRX2 as usize] & NRX2_ENV_PACE_MASK;
        self.volume = (self.data[NRX2 as usize] & NRX2_VOLUME_MASK) >> 4;
    }
}
```

Inside `update_envelope`, we've set up a simple timer. So long as `env_timer` is greater than 0, it decrements down, and upon hitting zero we'll modify our volume value, which we'll come to in a moment. Note that if the envelope pace value stored in `NRX2` is 0, then that's considered for the envelope to be disabled entirely, hence the handling there. Inside of `trigger` the initial value of the `env_timer` and `volume` is set.

Modifying the volume in the envelope is also pretty intuitive. The direction of the change -- whether it's increasing or decreasing -- is set in the 3rd bit of the `NRX2` register. The volume then increasing in that direction, but cannot exceed 0xF or go below 0 in this fashion. Finally, the timer is reset back to the pace value and the process repeats.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

const NRX2_VOLUME_MASK: u8 = 0xF0;
const NRX2_ENV_DIR_BIT: u8 = 3;
const NRX2_ENV_PACE_MASK: u8 = 0x7;

impl SquareChannel {
    pub fn update_envelope(&mut self) {
        let envelope_pace = self.data[NRX2 as usize] & NRX2_ENV_PACE_MASK;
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
}
```

This has been a long chapter with quite a bit of information, but we're nearly at the end. The last thing we'll do for now is actually utilize our `volume` value. This is done, as you might expect, in our `get_sample` function. Rather than just returning 1 or 0, we should use the `volume`.

```rust
// In apu/square_channel.rs

// Unchanged code omitted

impl SquareChannel {
    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let duty_pattern = (self.data[NRX1 as usize] & NRX1_DUTY_MASK) >> 6;
        let digital = if DUTY_BITS[duty_pattern as usize].get_bit(self.duty_pos) { self.volume } else { 0 };
        digital as f32
    }
}
```

Lastly, we don't just want to return the `digital` value straight. Instead, we need to map it to an analog value. This analog value needs to range between -1.0 and 1.0. As we stated earlier, `volume` can only range between 0 and 15, so the appropriate conversion should be to divide by half that maximum -- 7.5 -- which would give us a volume range of 0.0 and 2.0, then subtract 1, giving a final range of -1.0 to 1.0

```rust
// In apu/square_channel.rs

// Unchanged code omitted

impl SquareChannel {
    pub fn get_sample(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        let duty_pattern = (self.data[NRX1 as usize] & NRX1_DUTY_MASK) >> 6;
        let digital = if DUTY_BITS[duty_pattern as usize].get_bit(self.duty_pos) { self.volume } else { 0 };
        (digital as f32 / 7.5) - 1.0
    }
}
```

This was a lot to take in, but we finally have enough behavior here to generate a pretty accurate square wave channel. This actually is all of the behavior for Channel 2, although Channel 1 has one extra parameter to implement. Before we do that though, let's go ahead and hook up our APU to our frontends and see how things are sounding.
