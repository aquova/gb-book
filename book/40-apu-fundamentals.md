# XL. APU - Fundamentals

[*Return to Index*](../README.md)

[*Previous Chapter*](39-apu-setup.md)

If you're coming from an audio background, you have my apologies, as this tutorial is going to largely spell out every little detail. I personally find digital audio mechanics rather unintuitive, and I shall assume that most of audience feels the same way. There are some pre-existing Game Boy audio resources out there -- and to them I owe a great debt -- but I feel that even they over-assume how much a layman knows coming in. I shall not make that same assumption.

Let's start from the beginning. A Game Boy produces sound by rapidly vibrating the membrane of its speaker with electrical pulses. This vibration of the speaker compresses the air towards the player, which in turn vibrates their eardrum, which we interpret as sound. If you sent a pure, direct current voltage to a speaker, its electromagnet would push the speaker membrane forward... and that's it. You wouldn't hear anything after this, as the speaker is no longer compressing the air around it; it might as well be turned off. Instead, it's the variations in voltage strength that moves the speaker between different positions which, when done in a regular pattern, produces noise.

You've probably seen audio represented as a 2D wave graph. The X-axis of these graphs represent time, as you would expect, while the Y-axis of the graph represents the "strength" of the system. Because all of this is an analog system which directly influences the next stage, the Y-position of that graph represents a few different things at once. It represents the strength of the DC voltage, which in turn determines the position of the speaker membrane, which in turn determines how compressed the air is as it radiates away from the console. You can think of these graphs in any of these terms and still be correct, just whatever makes the most sense for your mental model.

TODO: Insert waveform

### Wave Characteristics

There are a few characteristics of these waves that distinguish one sound effect from another. The simplest is the amplitude, or the height of the wave from lowest to highest. This determines the volume. As I said, you can think of this wave as the position of the speaker membrane. All other things being equal, if the distance the speaker is vibrating back and forth is rather small, it's displacing a smaller amount of air, which sounds softer to our ears. However, if the reverse is true, and the speaker is making grand, exaggerated motions, then this sounds much louder. As we'll see, the game developer has the ability to change the volume not only of the entire outputted sound, but also of individual sound effects. The Game Boy also had a slide wheel to manually turn down the power to the speaker amplifier. This is a hardware feature we won't be emulating at all, it's directly analogous to our emulation user just turning down the volume on their PC.

Following the wave amplitude is the "frequency". This is how many waves -- peaks and valleys -- go by in a fixed amount of time. If you had a wave that went from maximum to minimum and back in exactly one second, this would be known as a 1 Hertz (Hz) wave. If you saw 60 ups and downs in a second, that's 60 Hz, and so on. The human ear is only capable of hearing a specific range of frequencies -- typically between 20 Hz and 20 kHz -- which varies from person to person and also as we age. You'll sometimes hear this referred instead as the "period". This is just another way to think about the same thing. If I said something happens 60 times per second, that's the same as saying each instance takes (on average) 1/60th of a second. Game Boy documentation has actually been standardizing around using "period" to reduce confusion, so in this guide I shall continue to do the same, just remember there is a direct relationship there.

TODO: Hearing range diagram from Wikipedia

As you might have guessed by knowing that we can only hear a range of frequencies, the frequency determines the pitch (or note) of the sound. The higher the frequency, the higher pitched the sound is, and vice versa. For example, a rather well-known frequency is 440 Hz, which is the note A above middle C, which is commonly used for musical tuning. To reiterate, this means that if our speaker vibrates in and out 440 times per second, we shall hear the A note.

Lastly, we have the shape of the wave itself. A wave is simply an oscillating, repeating pattern, but it can take on many different shapes. The simplest is perhaps the "square wave", which jumps immediately back and forth between some high and low level. Sinusoidal waves gradually migrate between the maximum and minimums, while sawtooth or triangle waves change at a linear rate. You can have any wave pattern you like, so long as it's repeating, and the pattern itself determines something called the "timbre". The timbre is basically how we perceive the sound, and distinguish one sound from another. A singer can produce the same note frequency as a musical instrument, but we are able to hear the difference between the two. This is due to their timbre, which is categorized by the shape of the wave.

TODO: Different wave patterns

Theoretically, this is what makes up the noises that a Game Boy produces, which we need to replicate. There are other auditory factors as well, of course, such as defining how the sounds should change over time, or how long they should last. It might seem daunting at first to visualize how every game is storing its audio data, but just like the PPU, that's outside the scope of what we are being asked to do. We simply need to watch a section of RAM, take the data out of it, and perform the correct operations upon it so that be converted into a format that our frontends understand how to deliver to the speakers. It's up to the developer how they want to generate the sounds they want, we simply process what they give to us, just like the PPU. The confusing part, which we need to answer, is what exactly this data looks like, and how it is stored.

### The Game Boy Audio Capabilities

The Game Boy essentially can play four different sound effects at any given time, which are referred to as "channels". If you've ever played a game like *Pokemon Red/Blue* and noticed that during some particularly flashy effects, the background music cuts out briefly in favor of a new sound effect, this is due to the developers hitting this four channel limit. These channels are not interchangable, each of them has its own specific behavior, which means that we will need to implement each channel's behavior separately. They all must obey the physical characteristics described above, so each of the channels do share a sizable amount of behavior.

Channels 1 and 2 in particular are the closest in similarity, with Channel 1 having one additional behavior that Channel 2 does not. These are both square waves, which as mentioned above, means that their auditory contribution goes (ideally) between a maximum and minimum value. Connecting the dots to our Game Boy system, you can see how a square wave would lend itself well to a binary computer system, as a square wave can be represented simply as a 0 for low and 1 for high. For that reason, Channels 1 and 2 are perhaps the easiest to understand conceptionally, and the first that we'll implement. This is perhaps a good time to mention the last theoretical part of an audio system, converting our digital data to something that an analog speaker can be driven with. This is, appropriately, done via a process known as "Digital to Audio Conversion" (DAC). If you're an audiophile, you've probably heard this term before, as it can often make or break audio hardware, and often has its own specialized (and expensive) circuitry.<sup>1</sup> The Game Boy, perhaps not surprising, doesn't have the most sophisticated DAC

Channel 3 is similar in many ways to the square waves, with the biggest difference being that it plays an arbitrary wave form provided by the game developer. This is done by providing a special section of RAM for waveform data to be stored in, which the APU will then play back. We'll tackle this after we understand the concepts better. Lastly is Channel 4, the noise channel. This is exactly as the name would suggest, a random (but not really) waveform which is utilized for a variety of uses. In the hands of talented audio engineers, it can be utilized quite effectively to give music and sound effects extra oomp, but its existence is also why some Pokemon cries sound a bit like hot trash.

<sup>1</sup> If you're an audiophile, you're also going to be very disappointed with the simplistic DAC calculations we'll be doing.

### Memory Map

Before we jump back into the implementation, let's take a moment to look at the Game Boy audio memory map. As stated, it is enclosed inside what we broadly called the I/O range, running from 0xFF10 to 0xFF3F. This includes not only the audio control registers but also the Wave Pattern RAM for Channel 3. Each of the four channels has five allotted special RAM addresses for their own control (although not all the channels actually use all five), alongside three master control registers. These three global registers -- running from 0xFF24 to 0xFF26 -- control which channels are turned on, which channels are playing out of the left or right headphone, as well as the overall volume. These are referred to as registers NR50 through NR52 (I *believe* NR stands for "Noise Register"), where the '5' means they're the global registers. As you can imagine, Channel 1 has the NR1x registers, Channel 2 NR2x, and so on.

Rather nicely, these NR registers follow a nice pattern for each channel, although there are some exceptions.

- NRx0 is usually a channel-specific feature, if used at all.
- NRx1 is the 'length timer', which is used to automatically shut off a channel after a some period of time.
- NRx2 is the volume and 'envelope', which we'll define in more detail later, but basically determines how a wave pattern changes over time.
- NRx3 is for the period (or at least the low byte of it).
- NRx4 also has the high period value data, as well as triggering behavior to occur immediately if some bits are written to.

Hopefully this primer sets a solid image of what exactly we're asked to create, and how that translates to what the player will eventually hear. It's easier to understand something by doing it, of course, so without further ado let's jump into the implementation of the different audio channels.

[*Next Chapter*](41-apu-square-wave.md)
