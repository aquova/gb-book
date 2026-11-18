# XXXIX. APU - Setup

[*Return to Index*](../README.md)

[*Previous Chapter*](38-battery-saves.md)

When I first published this tutorial to the public, it ended right here. It covered handling the CPU, PPU, Cartridge, Input, RAM, but stopped just shy of crafting a full Game Boy experience by not covering audio. And from what I can tell looking at other tutorials, this is not terribly unique. Compared to the wealth of knowledge available in the CPU and PPU, the APU ("Audio Processing Unit") remains sorely unexplained. It's not because it's a terribly difficult subsystem to emulate -- in fact, I would say there's way fewer edge cases to worry about than the PPU -- but because it's just not intuitive for most developers.

I think most of us have a pretty good mental model of how graphics work. You have a 2D grid of pixels, they're made up of red, green, and blue elements, and if you make them display correctly you can see a picture. You can imagine the data structures involved in storing and crafting that, you can find ample options of libraries to help you render. Audio though? Where do you even begin? Creating a program that will play an `.mp3` file isn't too daunting, but if I asked you to play a single, arbitrary note, I imagine most of us would pause. That's not even including the effort required in setting up the entire Game Boy APU subsystem itself.

Well, look no further. These next series of chapters will dive into the creation of the APU, and even go into the fundamentals of digital audio in attempt to demystify how it all functions. Fortunately, we don't even require any additional libraries, both SDL on the desktop and the built-in Web Audio API in the browser can play the waveforms that our emulator generates, it's just a matter of navigating the correct formats.

Before we explore what a Game Boy is doing, let's get the boilerplate code out of the way. This will look very similar to how we established the PPU -- creating new modules, connecting read and write functions to our bus, and expanding our memory map. This work needs to be done, and doesn't require any particular knowledge of what the APU will eventually be doing, so let's start there.

## The APU module

Like most of our other subsystems, let's start by creating a new `apu` directory with `mod.rs` file, and noting its existence in our `lib.rs` file. Since it's been a while, here is what our entire emulator structure currently looks like.

```
.
├── core
│   ├── Cargo.lock
│   ├── Cargo.toml
│   └── src
│       ├── apu
│       │   └── mod.rs
│       ├── bus.rs
│       ├── cart
│       │   ├── mod.rs
│       │   └── rtc.rs
│       ├── cpu
│       │   ├── mod.rs
│       │   └── opcodes.rs
│       ├── io.rs
│       ├── lib.rs
│       ├── ppu
│       │   ├── modes.rs
│       │   ├── mod.rs
│       │   ├── sprite.rs
│       │   └── tile.rs
│       ├── timer.rs
│       ├── utils.rs
│       └── wram.rs
├── desktop
│   ├── Cargo.lock
│   ├── Cargo.toml
│   └── src
│       ├── debug.rs
│       └── main.rs
├── html
│   ├── index.html
│   └── index.js
└── wasm
    ├── Cargo.lock
    ├── Cargo.toml
    └── src
        └── lib.rs
```

```rust
// In core/src/lib.rs

pub mod apu;
pub mod bus;
pub mod cart;
pub mod cpu;
pub mod io;
pub mod ppu;
pub mod timer;
pub mod wram;
pub mod utils;
```

By now, setting up a new module should be a familiar process, and as usual our next step is to create a new class in our `apu/mod.rs` file, with a constructor, RAM array, and read and write functions, which we will connect to `bus.rs`. However, if you recall our memory map, this might seem somewhat perplexing. There are very few addresses left unaccounted for, where does the APU slot in?

TODO: Memory map

The Audio RAM actually already exists in our code, although it isn't really doing anything other than storing values that aren't being properly utilized. Currently, our I/O RAM ranges from 0xFF00 to 0xFF3F, but very little of that is dedicated to the functionality we've handled so far, that is the button inputs. Some of it is for the link cable functionality (which we will continue to not worry about), but a large chunk of that are actually audio registers, which we now need to reclaim. We can begin by reducing the `IO_STOP` variable from 0xFF3F down to 0xFF0F.

```rust
// In io.rs

// Unchanged code omitted

pub const IO_START: u16   = 0xFF00;
pub const IO_STOP: u16    = 0xFF0F;

const JOYPAD_ADDR: u16    = 0xFF00;
const IO_SIZE: usize      = (IO_STOP - IO_START + 1) as usize;
```

0xFF10 through 0xFF3F is now free to be owned by our new APU module, so let's go ahead and create the foundations of that.

```rust
// In apu/mod.rs

pub const ARAM_START: u16 = 0xFF10;
pub const ARAM_STOP: u16 = 0xFF3F;
const ARAM_SIZE: usize = (ARAM_STOP - ARAM_START + 1) as usize;

pub struct Apu {
    ram: [u8; ARAM_SIZE],
}

impl Apu {
    pub fn new() -> Self {
        Self {
            ram: [0; ARAM_SIZE],
        }
    }

    pub fn update(&mut self, cycles: u8) {

    }

    pub fn read_u8(&self, addr: u16) -> u8 {
        let relative_addr = addr - ARAM_START;
        self.ram[relative_addr as usize]
    }

    pub fn write_u8(&mut self, addr: u16, val: u8) {
        let relative_addr = addr - ARAM_START;
        self.ram[relative_addr as usize] = val;
    }
}
```

I combined a few steps together there, but all of this are patterns that we've implemented several times before, it shouldn't be anything too new or confusing. Let's go ahead and hook up our three new functions. The read and write are directly handled from with `bus.rs`, but like the PPU, calling the `update` function will eventually be handled by the CPU's `tick` function, so we will need to tunnel it a bit to get up there.

```rust
// In bus.rs

// Unchanged code omitted

impl Bus {
    pub fn read_ram(&self, addr: u16) -> u8 {
        match addr {
            ROM_START..=ROM_STOP => {
                self.rom.read_cart(addr)
            },
            VRAM_START..=VRAM_STOP => {
                self.ppu.read_vram(addr)
            },
            EXT_RAM_START..=EXT_RAM_STOP => {
                self.rom.read_ram(addr)
            },
            WRAM_START..=ECHO_STOP => {
                self.wram.read_u8(addr)
            },
            OAM_START..=OAM_STOP => {
                self.ppu.read_oam(addr)
            },
            IO_START..=IO_STOP => {
                self.io.read_u8(addr)
            },
            ARAM_START..=ARAM_STOP => {
                self.apu.read_u8(addr)
            },
            LCD_REG_START..=LCD_REG_STOP => {
                self.ppu.read_lcd_reg(addr)
            },
            HRAM_START..=HRAM_STOP => {
                let relative_addr = addr - HRAM_START;
                self.hram[relative_addr as usize]
            },
            _ => {
                0
            }
        }
    }

    pub fn write_ram(&mut self, addr: u16, val: u8) -> bool {
        let mut battery_write = false;
        match addr {
            ROM_START..=ROM_STOP => {
                self.rom.write_cart(addr, val);
            },
            VRAM_START..=VRAM_STOP => {
                self.ppu.write_vram(addr, val);
            },
            EXT_RAM_START..=EXT_RAM_STOP => {
                self.rom.write_ram(addr, val);
                battery_write = true;
            },
            WRAM_START..=ECHO_STOP => {
                self.wram.write_u8(addr, val)
            },
            OAM_START..=OAM_STOP => {
                self.ppu.write_oam(addr, val);
            },
            IO_START..=IO_STOP => {
                self.io.write_u8(addr, val);
            },
            ARAM_START..=ARAM_STOP => {
                self.apu.write_u8(addr, val);
            },
            LCD_REG_START..=LCD_REG_STOP => {
                if addr == OAM_DMA {
                    self.dma_transfer(val);
                }
                self.ppu.write_lcd_reg(addr, val)
            },
            HRAM_START..=HRAM_STOP => {
                let relative_addr = addr - HRAM_START;
                self.hram[relative_addr as usize] = val;
            },
            _ => {}
        }
        battery_write
    }

    pub fn update_apu(&mut self, cycles: u8) {
        self.apu.update(cycles);
    }
}
```

Again, nothing too new or scary there. This new `update_apu` function gets updated in the CPU's `tick`, as I said, but unlike the other functions handled there, it doesn't need any return type -- and spoilers, it actually will stay that way. We simply need the CPU to inform the APU of how many cycles have elapsed, so they can stay in sync.

```rust
// In cpu/mod.rs

// Unchanged code omitted

impl Cpu {
    pub fn tick(&mut self) -> bool {
        self.last_read = None;
        self.last_write = None;
        let mut draw_time = false;
        let cycles = if self.halted { 1 } else { opcodes::execute(self) };
        let ppu_result = self.bus.update_ppu(cycles);
        if ppu_result.irq {
            self.enable_irq_type(Interrupts::Stat, true);
        }
        match ppu_result.lcd_result {
            LcdResults::RenderFrame => {
                // Render final scanline
                self.bus.render_scanline();
                self.enable_irq_type(Interrupts::Vblank, true);
                draw_time = true;
            },
            LcdResults::RenderLine => {
                self.bus.render_scanline();
            },
            _ => {},
        }

        self.bus.update_apu(cycles);

        let timer_irq = self.bus.update_timer(cycles);
        if timer_irq {
            self.enable_irq_type(Interrupts::Timer, true);
        }

        if let Some(irq) = self.check_irq() {
            self.trigger_irq(irq);
        }
        draw_time
    }
}
```

That's it, a single function call following the PPU's update. With that, the basic boilerplate is once again in place. The APU's update and RAM access functions are hooked up and in sync with the rest of the system. Before we can go any further, we need to sit down and have a lesson in Game Boy audio before we can even begin to understand what we are being asked to implement.

[*Next Chapter*](40-apu-fundamentals.md)
