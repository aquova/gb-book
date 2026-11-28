import init, * as wasm from "./wasm.js"

const SCALE = 3
const WIDTH = 160
const HEIGHT = 144
const SAMPLES_PER_SEC = 44100

const FPS = 59.73
const FRAME_DELAY = 1000 / FPS
const MAX_LAG = 100
let next_frame = 0
let frame_timer = null

let canvas = document.getElementById("canvas")
canvas.width = WIDTH * SCALE
canvas.height = HEIGHT * SCALE

let audioCtx = null
let next_time = 0

let ctx = canvas.getContext("2d")
ctx.fillStyle = "#FFFFFF"
ctx.fillRect(0, 0, canvas.width, canvas.height)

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

    src.buffer = audio_buffer
    src.connect(audioCtx.destination)
    next_time = Math.max(next_time, audioCtx.currentTime)
    src.start(next_time)
    next_time += audio_buffer.duration
}

function draw(gb) {
    gb.draw_screen()
    if (SCALE != 1) {
        let ctx = canvas.getContext('2d')
        ctx.imageSmoothingEnabled = false
        ctx.drawImage(canvas, 0, 0, WIDTH, HEIGHT, 0, 0, canvas.width, canvas.height)
    }
}

run().catch(console.error)
