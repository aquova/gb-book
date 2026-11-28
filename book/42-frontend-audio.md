# XLII. Frontend Audio Setup

[*Return to Index*](../README.md)

[*Previous Chapter*](41-apu-square-wave.md)

With our `SquareChannel` object is a stable place, let's now hook up the pipeline connecting our APU and channel functions all the way up to our two frontends, so that we can take a listen to our progress thus far. Currently, most of our implementation is within `square_channel.rs`, so the next obvious step is to flesh out the `apu/mod.rs` file.

We do have some things here already, mostly our usual boilerplate functions. Reading, writing, updating, and those connections up to the Bus. Let's start with reading and writing. Presently, accessing a memory address within the APU's range just accesses its `ram` array. As we've discovered though, this isn't accurate, as each of the channels has their own control registers and data arrays. Thus, we will need to chip away at that `ram` section and forward it correctly to the appropriate channel object.

We did already make `channel1` and `channel2` member variables, along with their memory ranges, which we can again utilize.

```rust
// In apu/mod.rs

// Unchanged code omitted

impl Apu {
    pub fn read_u8(&self, addr: u16) -> u8 {
        match addr {
            CHAN1_START..=CHAN1_STOP => {
                self.channel1.read(addr)
            },
            CHAN2_START..=CHAN2_STOP => {
                self.channel2.read(addr)
            },
            _ => {
                let relative_addr = addr - ARAM_START;
                self.ram[relative_addr as usize]
            }
        }
    }

    pub fn write_u8(&mut self, addr: u16, val: u8) {
        match addr {
            CHAN1_START..=CHAN1_STOP => {
                self.channel1.write(addr, val);
            },
            CHAN2_START..=CHAN2_STOP => {
                self.channel2.write(addr, val);
            },
            _ => {
                let relative_addr = addr - ARAM_START;
                self.ram[relative_addr as usize] = val;
            }
        }
    }
}
```

Nice and simple. Note that this means that there are values in our `ram` array that really can't be accessed now, since `ARAM_START` aligns with `CHAN1_START`. For now, let's leave this as is. We still have two more channels to implement, so we'll wait until those are done before adjusting our `ram` array to be the correct, final size.

### The Frame Sequencer

What's less simple is the `update` function. We created three "update" functions within our `SquareChannel` class -- `update_length`, `update_envelope`, and `update_period`. These had to exist separately, as all three will (annoyingly) get called at different times. Each of these run on their own clocks, with a mechanism known as the "frame sequencer" dividing up the master clock.

You can think of the Frame Sequencer as storing an index value, which can range from 0 to 7. Every 8192 T-cycles (2048 M-cycles), the index value goes up by one. Depending on what that new index value is, some of the subsystems may or may not be triggered, depending on their own timing. Here's a reference to get an idea on which subsystems should be updated at each point.

| Step | Length | Envelope | Sweep |
| ---- | ------ | -------- | ----- |
|  0   |  Tick  |    -     |   -   |
|  1   |   -    |    -     |   -   |
|  2   |  Tick  |    -     | Tick  |
|  3   |   -    |    -     |   -   |
|  4   |  Tick  |    -     |   -   |
|  5   |   -    |    -     |   -   |
|  6   |  Tick  |    -     | Tick  |
|  7   |   -    |   Tick   |   -   |

Don't worry about Sweep for now, that's related to the Channel 1 exclusive behavior we haven't implemented yet. I'll admit I have a hard time visualizing *why* each of these mechanisms run when they do, but I think unless we want to dive deep into audio engineering and music theory, we will have to accept it as truth that this is what is required in making Game Boy audio.

We will handle this with two new variables. Firstly, we'll add a `frame_seq` variable to keep track of this 0-7 step value. It's whenever this value changes that the appropriate update function should be called, as according to that table. Secondly, we need to prevent the `frame_seq` from ticking up every single `update` call. It should only happen every 8192 T-cycles/2048 M-cycles, which we'll handle with an appropriately named `frame_seq_helper` value. This will simply store the number of elapsed cycles, and once it hits that value, `frame_seq` will increment and any needed function calls will fire. If you recall, we've been doing everything in M-cycles, and that is what the bus is passing into our `update` function, so we'll use the 2048 number. It's also likely that this function will be updated after multiple cycles have elapsed, so we want to do all of this in a loop, ensuring that all the evaluations are done for every elapsed cycle.

Note also how `update_period` isn't mentioned at all in that table. That's because it is not controlled by the Frame Sequencer, it runs directly off the system clock. This means that while the other functions have to wait for `frame_seq` to increment before even having a chance to get called, `update_period` is actually getting called quite often.

```rust
// In apu/mod.rs

// Unchanged code omitted

const CYCLES_PER_FRAME_SEQ: u16 = 2048;

pub struct Apu {
    ram: [u8; ARAM_SIZE],
    frame_seq: u8,
    frame_seq_helper: u16,
    channel1: SquareChannel,
    channel2: SquareChannel,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ram: [0; ARAM_SIZE],
            frame_seq: 0,
            frame_seq_helper: 0,
            channel1: SquareChannel::new(CHAN1_START),
            channel2: SquareChannel::new(CHAN2_START),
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
                }

                if self.frame_seq == 7 {
                    self.channel1.update_envelope();
                    self.channel2.update_envelope();
                }
            }
            self.channel1.update_period();
            self.channel2.update_period();
        }
    }
}
```

Note how this matches the table above. For every cycle that has elapsed, we increase our `frame_seq_helper` by one. If that value ever hits 2048 elapsed M-cycles, then it gets reset back to zero, the `frame_seq` value itself moves ahead, and depending on the table above, the appropriate function is called. `update_period`, on the other hand, is outside of that check altogether, it just gets called with every cycle that has elapsed. Because Channels 1 and 2 are so similar, they have all the same function calls, but that won't be the case for Channels 3 and 4, nor with the extra Channel 1 behavior we have yet to add.

### Sample Rate Calculation

Recall how our PPU would trigger a frame to be drawn after an appropriate number of cycles had elapsed? Well, a similar sort of behavior applies to the APU as well. As the APU chugs along updating its periods, envelopes, and lengths, it is generating audio samples that need to be gathered up and sent to the frontends for playback.

How often it should do so gets a little complicated. Our frontend audio libraries are expecting us to deliver some number of audio samples, which it will play back. Providing a pile of samples isn't enough for playback though, they also need to know how many of them are meant to fit into a second of audio, often referred to as the "sample rate". So long as we're consistent and the number of samples we gather every second matches the sample rate we tell the audio libraries, everything will match up. However, there are some common industry-wide sample rates that we'd be wise to adopt. Perhaps the most common of these is 44,100 Hz, so widely used that it even has [its own Wikipedia page](https://en.wikipedia.org/wiki/44,100_Hz). Long story short, it's widely used because that's what CDs used, and who are we to disagree.

So that's how many samples we should be gathering up every second. Now we need to figure out how many cycles we need to wait between gathering cycles. This might not be too obvious on how to calculate, but if you write out the calculation it becomes more clear. We know how many samples per second we need, and need to find out how many cycles per second, the other variable we need to know is the cycles per second of the system, so that the seconds cancel out when you divide.

```
Cycles   Sample   Cycles
------ / ------ = ------
Second   Second   Sample
```

The cycles per second is simply how many M-cycles elapse every second in the CPU. You would think that this would be a constant that we've used somewhere before, but we actually haven't spelled it out in this way, instead using the framerate to determine how many cycles should elapse. Well, it turns out that the CPU clock is configured for exactly 2<sup>20 M-cycles to elapse every second. We can define a few constants for these values and, along with a new timer, all a new `mix_samples` function to gather up the samples at the correct rate.

As I alluded to, the two frontends will also care about our sample rate, so that constant should go into our `utils.rs` file. The others are fine living in `apu/mod.rs`.

```rust
// In utils.rs

// Unchanged code omitted

pub const SAMPLES_PER_SEC: f32 = 44100.0;
```

```rust
// In apu/mod.rs

// Unchanged code omitted

use crate::utils::*;

const CYCLES_PER_SECOND: f32 = 1048576.0; // Global M-cycles per second (2^20)
const CYCLES_PER_SAMPLE: f32 = CYCLES_PER_SECOND / SAMPLES_PER_SEC;
const CYCLES_PER_FRAME_SEQ: u16 = 2048;

pub struct Apu {
    ram: [u8; ARAM_SIZE],
    sample_counter: f32,
    frame_seq: u8,
    frame_seq_helper: u16,
    channel1: SquareChannel,
    channel2: SquareChannel,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ram: [0; ARAM_SIZE],
            sample_counter: 0.0,
            frame_seq: 0,
            frame_seq_helper: 0,
            channel1: SquareChannel::new(CHAN1_START, true),
            channel2: SquareChannel::new(CHAN2_START, false),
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
                }

                if self.frame_seq == 7 {
                    self.channel1.update_envelope();
                    self.channel2.update_envelope();
                }
            }
            self.channel1.update_period();
            self.channel2.update_period();

            self.sample_counter += 1.0;
            if self.sample_counter > CYCLES_PER_SAMPLE {
                self.sample_counter -= CYCLES_PER_SAMPLE;
                self.mix_samples();
            }
        }
    }

    fn mix_samples(&mut self) {
        // TODO
    }
}
```

Both the new constants and `sample_counter` need to be `f32` as the cycles per second divided by the samples per second does not come out to an integer value. This is why we need to subtract `CYCLES_PER_SAMPLE` from `sample_counter` once it surpasses that value, rather than resetting it to zero. Just resetting it to zero would lose track of any remainder and slowly get us off sync.

### Mixing Samples

We now have a new `mix_samples` function that is being appropriately called to gather audio samples at the right time for our frontends to play them. This function will gather up those samples from each of the channels and combine them together. After all, while we might think of the four channels as doing four distinct thing, only one waveform can come out of your speakers at any given time. Not to mention that we also need to handle both speakers playing audio, even if they're going to be playing the same thing.

To do this, we'll simply maintain an audio buffer that will store audio samples. Every time `mix_samples` is called, we'll grab the latest sample from each of the channels, combine them together, then stick it into the audio buffer. Whenever the frontends are ready to actually play what we have, it can reach in and grab the buffer, not unlike how we structured the framebuffer and the PPU.

Let's start with the audio buffer. As our `SquareChannel::get_sample` returns a `f32`, that is what our buffer should contain as well. The nice thing about waves is that in order to combine them, you simply add them together. Thus, to combine two channels' samples together, you just add those two values. However, we do also need to divide by the number of channels, otherwise each additional channel would make the output louder and louder, which isn't how our system should function. Playing one sound effect should be just as loud as playing four.

Finally, the frontend audio libraries expect each stereo output to be contained in the same buffer, just alternating. So the buffer will contain the sample for left speaker, then the right, then left, right, left, etc. We'll worry about differences between the two later, for now we just want to hear something, so we'll put the same sample into the buffer twice, to simulate mono audio.

```rust
// In apu/mod.rs

// Unchanged code omitted

pub struct Apu {
    ram: [u8; ARAM_SIZE],
    audio_buffer: Vec<f32>,
    sample_counter: f32,
    frame_seq: u8,
    frame_seq_helper: u16,
    channel1: SquareChannel,
    channel2: SquareChannel,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ram: [0; ARAM_SIZE],
            audio_buffer: Vec::new(),
            sample_counter: 0.0,
            frame_seq: 0,
            frame_seq_helper: 0,
            channel1: SquareChannel::new(CHAN1_START, true),
            channel2: SquareChannel::new(CHAN2_START, false),
        }
    }

    fn mix_samples(&mut self) {
        let chan1 = self.channel1.get_sample();
        // let chan2 = self.channel2.get_sample();

        // let sample = (chan1 + chan2) / 2.0;
        let sample = chan1;

        self.audio_buffer.push(sample); // L
        self.audio_buffer.push(sample); // R
    }
}
```

You'll notice I've done something here that I don't think I've done anywhere else in this guide -- left code commented. The commented sections are actually the correct lines for mixing two audio channels together, but before we hear two at once, I just want to leave a single channel in. Once we get everything working in our frontend, let's listen to just the first audio channel, then we can hear both at once, to get a sense of how two audio channels can sound completely different, even with the same waveform function.

Last but not least, we'll need to create a function to access our audio buffer from the parent object. There is a caveat here though, we don't just want to access our audio buffer, we also need to empty it after the samples have been played. This can be achieved in a few different ways, but I'm going to use the Rust std `mem::take` function. This will return the value of our buffer while also emptying it out.

```rust
// In apu/mod.rs

// Unchanged code omitted

use std::mem::take;

impl Apu {
    pub fn take_buffer(&mut self) -> Vec<f32> {
        take(&mut self.audio_buffer)
    }
}
```

### Plugging It All In

That's everything in our `apu/mod.rs` file for now, now we get to connect everything up to the frontends again. We already took the time to hook up most of the APU functions from within `bus.rs`, the only exception being the new `take_buffer` function. Let's create an intermediary function to handle that.

```rust
// In bus.rs

// Unchanged code omitted

impl Bus {
    pub fn get_audio_buffer(&mut self) -> Vec<f32> {
        self.apu.take_buffer()
    }
}
```

Above the Bus is our `cpu/mod.rs` file. Here we also already hooked up the `update_apu` function, meaning we again just need to access our audio buffer.

```rust
// In cpu/mod.rs

// Unchanged code omitted

impl Cpu {
    pub fn get_audio_buffer(&mut self) -> Vec<f32> {
        self.bus.get_audio_buffer()
    }
}
```

That completes the core, on to the frontends, `desktop` first. Fortunately, SDL3 already supports playing audio samples, so we do not need to add any additional libraries. If you recall way back when, we created and initialized a `video_subsystem` object within our desktop, and appropriately it is now time to create an `audio_subsystem` analog. This is pretty boilerplate, and only requires the inclusion of our `SAMPLES_PER_SEC` constant we stored in the `utils.rs` file, as discussed above.

```rust
// In desktop/main.rs

// Unchanged code omitted

use gb_core::utils::{SCREEN_HEIGHT, SCREEN_WIDTH, DISPLAY_BUFFER, SAMPLES_PER_SEC};

use sdl3::audio::{AudioFormat, AudioSpec};

fn main() {
    // Initial setup, etc.
    let sdl_context = sdl3::init().unwrap();
    let video_subsystem = sdl_context.video().unwrap();
    let window = video_subsystem.window(title, WINDOW_WIDTH, WINDOW_HEIGHT).position_centered().opengl().build().unwrap();
    let mut canvas = window.into_canvas();
    canvas.clear();
    canvas.present();

    // New audio subsystem:
    let audio_subsystem = sdl_context.audio().unwrap();
    let spec = AudioSpec::new(Some(SAMPLES_PER_SEC as i32), Some(2), Some(AudioFormat::f32_sys()));
    let audio_stream = audio_subsystem.default_playback_device().open_device_stream(Some(&spec)).unwrap();
    audio_stream.resume().unwrap();
}
```

Much like how the audio initialization is right after the video, so will playing our audio buffer. Right between drawing our frame and sleeping until the next, we will fetch all of the samples in our audio buffer and instruct SDL to play them.

```rust
// In desktop/main.rs

// Unchanged code omitted

fn main() {
    // Event loop, etc.

    // Keep ticking until told to stop
    tick_until_draw(&mut gb, &mut gbd, filename);
    let frame = gb.render();
    draw_screen(&frame, &mut canvas);

    // Play our audio buffer:
    let samples = gb.get_audio_buffer();
    audio_stream.put_data_f32(&samples).unwrap();

    let now = Instant::now();
    next_frame += frame_delay;
    if now < next_frame {
        sleep(next_frame - now);
    } else if now - next_frame > Duration::from_millis(100) {
        next_frame = now;
    }
}
```

For the desktop frontend, that's it! On the WebAssembly side, things are also pretty similar to how we've implemented new behavior before. Luckily, the Web Audio API is built into modern browsers these days, so we also don't need any additional libraries for the web interface to have sound either. To begin, we'll hook up fetching the audio buffer into our `wasm` module.

```rust
// In wasm/lib.rs

// Unchanged code omitted

#[wasm_bindgen]
impl GB {
    #[wasm_bindgen]
    pub fn get_audio(&mut self) -> Vec<f32> {
        self.cpu.get_audio_buffer()
    }
}
```

The JavaScript addition is a little less intuitive than the Rust desktop one (perhaps not surprisingly). We will use the `AudioContext` interface to handle our sound, but it requires a bit more set up to ensure it is correctly activated, fed samples, and correctly cleared if the game changes.

To begin, we'll define our context and set it up when the player loads in a game file.

```js
// In html/index.js

// Unchanged code omitted

const SAMPLES_PER_SEC = 44100

let audioCtx = null
let next_time = 0

async function run() {
    await init()
    let gb = new wasm.GB()

    document.addEventListener("keydown", function(e) {
        gb.press_button(e, true)
    })

    document.addEventListener("keyup", function(e) {
        gb.press_button(e, false)
    })

    document.getElementById("fileinput").addEventListener("change", function (e) {
        // Stop previous game from rendering, if one exists
        if (frame_timer !== null) {
            clearTimeout(frame_timer)
            frame_timer = null
        }

        let file = e.target.files[0]
        if (!file) {
            alert("Failed to read file")
            return
        }

        let fr = new FileReader()
        fr.onload = function () {
            let buffer = fr.result
            const rom = new Uint8Array(buffer)
            gb.load_rom(rom)
            let title = gb.get_title()
            document.title = title

            if (!audioCtx) {
                audioCtx = new AudioContext()
            }
            audioCtx.resume()
            next_time = 0
            next_frame = performance.now()

            mainloop(gb)
        }

        fr.readAsArrayBuffer(file)
    }, false)
}
```

This initializes our `AudioContext` if one does not exist, as well as resets a new `next_time` variable. This will be used in our audio buffer handling.

Like the `desktop` version, the audio handling will go right after we draw the frame. This is a bit more complicated than in SDL, so I'm going to create a `play_audio` function to encapsulate it. Here, we shall get our audio buffer from the backend, convert it into a format that the Web Audio API can understand, then copy it over. I say a format that it can understand, as the backend core is currently structured to alternate each element between the left and right audio channel. That was exactly what SDL wanted, but we'll need to split it out for our Web Audio.

This is done by utilizing the `getChannelData` API to get each of the audio channel buffers, then populating them.

```js
// In html/index.js

// Unchanged code omitted

function mainloop(gb) {
    while (!gb.tick()) {}
    draw(gb)
    play_audio(gb)

    next_frame += FRAME_DELAY
    const now = performance.now()
    let delay = 0
    if (now < next_frame) {
        delay = next_frame - now
    } else if (now - next_frame > MAX_LAG) {
        next_frame = now
    }

    frame_timer = setTimeout(() => {
        mainloop(gb)
    }, delay)
}

function play_audio(gb) {
    let samples = gb.get_audio()
    if (samples.length == 0) {
        return
    }
    const audio_buffer = audioCtx.createBuffer(2, samples.length / 2, SAMPLES_PER_SEC)
    const src = audioCtx.createBufferSource()

    const left = audio_buffer.getChannelData(0)
    const right = audio_buffer.getChannelData(1)
    for (let i = 0; i < left.length; i++) {
        left[i] = samples[2 * i]
        right[i] = samples[2 * i + 1]
    }

    // TODO: Start playback
}
```

There is one final step. Unlike the `desktop`, which largely handled its own buffer and simply needed to be fed audio samples, the Web Audio needs a bit more hand-holding. We'll give it our buffer as expected, but we also need to give it a time index to begin at. This is the purpose of the `next_time` variable we created earlier. We instruct the context to play at a specific timestamp with the `start` function, then increment that timestamp by the duration of audio we have stored in the buffer.

```js
// In html/index.js

// Unchanged code omitted

function play_audio(gb) {
    let samples = gb.get_audio()
    if (samples.length == 0) {
        return
    }
    const audio_buffer = audioCtx.createBuffer(2, samples.length / 2, SAMPLES_PER_SEC)
    const src = audioCtx.createBufferSource()

    const left = audio_buffer.getChannelData(0)
    const right = audio_buffer.getChannelData(1)
    for (let i = 0; i < left.length; i++) {
        left[i] = samples[2 * i]
        right[i] = samples[2 * i + 1]
    }

    src.buffer = audio_buffer
    src.connect(audioCtx.destination)
    src.start(next_time)
    next_time += audio_buffer.duration
}
```

However, if we left it like this, `next_time` could easily get out of sync with our actual playback. Lag, moving the tab into the background, or many other situations could cause our time index to not match the actual playback. To correct for this, we'll always take the largest value between our timestamp and the actual time stored in the buffer, so that even if things get out of sync, they can quickly get readjusted.

```js
// In html/index.js

// Unchanged code omitted

function play_audio(gb) {
    let samples = gb.get_audio()
    if (samples.length == 0) {
        return
    }
    const audio_buffer = audioCtx.createBuffer(2, samples.length / 2, SAMPLES_PER_SEC)
    const src = audioCtx.createBufferSource()

    const left = audio_buffer.getChannelData(0)
    const right = audio_buffer.getChannelData(1)
    for (let i = 0; i < left.length; i++) {
        left[i] = samples[2 * i]
        right[i] = samples[2 * i + 1]
    }

    src.buffer = audio_buffer
    src.connect(audioCtx.destination)
    next_time = Math.max(next_time, audioCtx.currentTime)
    src.start(next_time)
    next_time += audio_buffer.duration
}
```

### Reaping Our Reward

With that, everything is all ready to go for both frontends.

TODO: Need to record video of both channel 1 alone and then with channels 1 and 2
