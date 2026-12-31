// Draws the holding screen: the empty table in the living room, out of focus, and a few words that fit every conversation. It
// never names a topic. `make.mjs` opens this in a browser and saves the picture, because Rust draws no text.

import { PerspectiveCamera, Scene, WebGLRenderer } from 'three'
import { OutlineEffect } from 'three/addons/effects/OutlineEffect.js'
import { room, stools } from '../src/stage/room'
import { seats } from '../src/stage/seats'
import { THEMES } from '../src/stage/theme'

/** As large as the video. */
const [WIDTH, HEIGHT] = [1920, 1080]

const renderer = new WebGLRenderer({ antialias: true, preserveDrawingBuffer: true })
renderer.setSize(WIDTH, HEIGHT)
renderer.shadowMap.enabled = true
const theme = THEMES.living_room
const { group, background } = room(theme)
const scene = new Scene()
scene.background = background
scene.add(group, ...stools(seats(8), theme))
const camera = new PerspectiveCamera(40, WIDTH / HEIGHT, 0.1, 100)
camera.position.set(4.5, 3.6, 9.5)
camera.lookAt(0, 1.5, 0)
new OutlineEffect(renderer, { defaultThickness: 0.003, defaultColor: [0.09, 0.06, 0.05] }).render(scene, camera)

const paper = document.createElement('canvas')
Object.assign(paper, { width: WIDTH, height: HEIGHT })
const pen = paper.getContext('2d')!
// A little larger than the picture, because its edges get lighter when it is out of focus.
pen.filter = 'blur(9px) brightness(0.5) saturate(0.85)'
pen.drawImage(renderer.domElement, -30, -17, WIDTH + 60, HEIGHT + 34)
pen.filter = 'none'
pen.textAlign = 'center'
pen.fillStyle = '#fff7ea'
pen.font = '600 150px "Segoe UI", system-ui, sans-serif'
pen.fillText('Hobha', WIDTH / 2, 545)
pen.font = '400 56px "Segoe UI", system-ui, sans-serif'
pen.fillText('Back in a moment', WIDTH / 2, 650)

const picture = document.createElement('img')
picture.id = 'holding'
picture.src = paper.toDataURL('image/png')
document.body.append(picture)
document.body.dataset.ready = 'yes'
