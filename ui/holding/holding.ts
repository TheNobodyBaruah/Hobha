// Draws the holding screen: the name, a few words that fit every conversation, and the pattern below them, like the first
// screen of the app in its dark look. It never names a topic. `make.mjs` opens this in a browser and saves the picture,
// because Rust draws no text.

import pattern from '../../assets/pictures/pattern.png'
import sign from '../../assets/pictures/sign.svg'

/** As large as the video. */
const [WIDTH, HEIGHT] = [1920, 1080]
/** The size of the name, and where its line and the words begin. */
const [NAME, LINE, WORDS] = [168, 550, 661]
const FONT = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif'

async function load(address: string): Promise<HTMLImageElement> {
  const picture = new Image()
  picture.src = address
  await picture.decode()
  return picture
}

function paper(): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const canvas = Object.assign(document.createElement('canvas'), { width: WIDTH, height: HEIGHT })
  return [canvas, canvas.getContext('2d')!]
}

/** The pattern in dark red. It is only a shape, and slowly appears below the words. */
function cloth(shape: HTMLImageElement): HTMLCanvasElement {
  const [canvas, pen] = paper()
  const [top, wide] = [HEIGHT * 0.64, 435]
  const high = (shape.height * wide) / shape.width
  for (let x = WIDTH / 2 - wide / 2 - 2 * wide; x < WIDTH; x += wide) {
    for (let y = top; y < HEIGHT; y += high) pen.drawImage(shape, x, y, wide, high)
  }
  const colour = pen.createLinearGradient(0, top, 0, HEIGHT)
  colour.addColorStop(0, 'rgb(200 16 46 / 0%)')
  colour.addColorStop(0.7, 'rgb(200 16 46 / 34%)')
  pen.globalCompositeOperation = 'source-in'
  pen.fillStyle = colour
  pen.fillRect(0, 0, WIDTH, HEIGHT)
  return canvas
}

const [canvas, pen] = paper()
const [shape, round] = await Promise.all([load(pattern), load(sign)])
pen.fillStyle = '#0c0b0e'
pen.fillRect(0, 0, WIDTH, HEIGHT)
pen.drawImage(cloth(shape), 0, 0)

pen.fillStyle = '#f1f0f2'
pen.font = `700 ${NAME}px ${FONT}`
pen.letterSpacing = `${-0.01 * NAME}px`
// The round sign is the "o", as in `src/parts/Name.svelte`.
const [before, after] = ['H', 'bha']
const [size, gap] = [0.86 * NAME, 0.05 * NAME]
const first = pen.measureText(before).width
const left = (WIDTH - first - size - 2 * gap - pen.measureText(after).width) / 2
pen.fillText(before, left, LINE)
pen.drawImage(round, left + first + gap, LINE - 0.784 * NAME, size, size)
pen.fillText(after, left + first + size + 2 * gap, LINE)

pen.letterSpacing = '0px'
pen.textAlign = 'center'
pen.font = `400 54px ${FONT}`
pen.fillText('Back in a moment', WIDTH / 2, WORDS)

const picture = document.createElement('img')
picture.id = 'holding'
picture.src = canvas.toDataURL('image/png')
document.body.append(picture)
document.body.dataset.ready = 'yes'
