// The faces (STG-14). Eyes and mouth are flat pictures from one sheet, which has the same order for every
// creature, so that each of them can show every expression.

import { BufferGeometry, CanvasTexture, Float32BufferAttribute, Mesh, MeshBasicMaterial, SRGBColorSpace, type Texture } from 'three'
import { withoutOutline } from './toon'

export const EYES = [
  'open', 'closed', 'up', 'squint',
  'confident', 'focused', 'determined', 'wide',
  'dizzy', 'half',
] as const // prettier-ignore
export const MOUTHS = ['closed', 'small', 'half', 'open', 'grin', 'wavy'] as const
export type Eyes = (typeof EYES)[number]
export type Mouth = (typeof MOUTHS)[number]

/** The sheet has four rows of four pictures: first the eyes, then the mouths. */
const SIDE = 4
export function cell(what: { eyes: Eyes } | { mouth: Mouth }): { column: number; row: number } {
  const number = 'eyes' in what ? EYES.indexOf(what.eyes) : EYES.length + MOUTHS.indexOf(what.mouth)
  return { column: number % SIDE, row: Math.floor(number / SIDE) }
}

/** The colours of a face, as the page writes them. */
export interface FaceColours {
  white: string
  pupil: string
  /** Of the skin around the eye. */
  lid: string
  line: string
  /** Of eyes that are only a line: closed or dizzy. Bright where the skin is dark. */
  shut: string
}

const PIXELS = 512
const CELL = PIXELS / SIDE

/** Draws the sheet. Each eye is the one on the right side of the picture; the other is its mirror image. */
export function drawFaces(colours: FaceColours): Texture {
  const picture = document.createElement('canvas')
  picture.width = picture.height = PIXELS
  const pen = picture.getContext('2d')
  if (!pen) throw new Error('no picture could be drawn')
  pen.lineCap = pen.lineJoin = 'round'
  const into = (what: Parameters<typeof cell>[0], draw: () => void) => {
    const { column, row } = cell(what)
    pen.save()
    pen.translate((column + 0.5) * CELL, (row + 0.5) * CELL)
    draw()
    pen.restore()
  }
  for (const eyes of EYES) into({ eyes }, () => drawEye(pen, eyes, colours))
  for (const mouth of MOUTHS) into({ mouth }, () => drawMouth(pen, mouth, colours))
  const texture = new CanvasTexture(picture)
  texture.colorSpace = SRGBColorSpace
  return texture
}

type Pen = CanvasRenderingContext2D

function path(pen: Pen, points: [number, number][], round = false) {
  pen.beginPath()
  pen.moveTo(...points[0]!)
  if (round && points.length === 3) pen.quadraticCurveTo(...points[1]!, ...points[2]!)
  else for (const point of points.slice(1)) pen.lineTo(...point)
}

function oval(pen: Pen, x: number, y: number, wide: number, high: number) {
  pen.beginPath()
  pen.ellipse(x, y, wide, high, 0, 0, 2 * Math.PI)
}

function drawEye(pen: Pen, eyes: Eyes, { white, pupil, lid, line, shut }: FaceColours) {
  pen.strokeStyle = eyes === 'closed' || eyes === 'dizzy' ? shut : line
  pen.lineWidth = 9
  if (eyes === 'closed') {
    path(pen, [[-36, -4], [0, 26], [36, -4]], true) // prettier-ignore
    return pen.stroke()
  }
  if (eyes === 'dizzy') {
    pen.lineWidth = 7
    pen.beginPath()
    for (let i = 0; i <= 90; i++) {
      const [angle, far] = [i / 6, 2 + i * 0.45]
      pen.lineTo(Math.cos(angle) * far, Math.sin(angle) * far)
    }
    return pen.stroke()
  }

  const wide = eyes === 'wide'
  const [across, high] = wide ? [46, 54] : [38, 48]
  const look = { up: -17, squint: -4, focused: 10, half: 14 }[eyes as string] ?? 2
  pen.save()
  oval(pen, 0, 0, across, high)
  pen.fillStyle = white
  pen.fill()
  pen.clip()
  oval(pen, eyes === 'up' ? 4 : -4, look, wide ? 14 : 23, wide ? 17 : 30)
  pen.fillStyle = pupil
  pen.fill()
  oval(pen, eyes === 'up' ? 12 : 4, look - 12, wide ? 5 : 8, wide ? 6 : 10)
  pen.fillStyle = '#ffffff'
  pen.fill()
  // The lids, as a line across the eye with skin above or below it. The nose is on the left.
  const lids: Partial<Record<Eyes, [number, number, 'above' | 'below'][]>> = {
    squint: [[-16, -20, 'above'], [24, 24, 'below']],
    confident: [[-31, -27, 'above']],
    focused: [[-14, -20, 'above'], [34, 34, 'below']],
    determined: [[0, -40, 'above']],
    half: [[2, 6, 'above']],
  } // prettier-ignore
  for (const [left, right, side] of lids[eyes] ?? []) {
    const edge = side === 'above' ? -80 : 80
    path(pen, [[-60, left], [60, right], [60, edge], [-60, edge]]) // prettier-ignore
    pen.closePath()
    pen.fillStyle = lid
    pen.fill()
    pen.stroke()
  }
  pen.restore()
  oval(pen, 0, 0, across, high)
  pen.lineWidth = 6
  pen.stroke()
}

function drawMouth(pen: Pen, mouth: Mouth, { line }: FaceColours) {
  pen.strokeStyle = line
  pen.fillStyle = '#6b1f2a'
  pen.lineWidth = 9
  const opened = (wide: number, high: number) => {
    oval(pen, 0, 0, wide, high)
    pen.save()
    pen.fill()
    pen.clip()
    oval(pen, 0, high, wide * 0.7, high * 0.7)
    pen.fillStyle = '#f08a86' // the tongue
    pen.fill()
    pen.restore()
    oval(pen, 0, 0, wide, high)
    pen.lineWidth = 7
    pen.stroke()
  }
  switch (mouth) {
    case 'closed':
      path(pen, [[-34, -8], [0, 26], [34, -8]], true) // prettier-ignore
      return pen.stroke()
    case 'small':
      path(pen, [[-14, 4], [2, 0], [16, 2]]) // prettier-ignore
      return pen.stroke()
    case 'half':
      return opened(26, 17)
    case 'open':
      return opened(33, 40)
    case 'grin':
      path(pen, [[-46, -16], [0, 62], [46, -16]], true) // prettier-ignore
      pen.closePath()
      pen.fillStyle = '#ffffff'
      pen.fill()
      return pen.stroke()
    case 'wavy':
      pen.beginPath()
      for (let x = -42; x <= 42; x += 3) pen.lineTo(x, 9 * Math.sin(x / 7))
      return pen.stroke()
  }
}

/** A round shape, such as a head: its middle, and how far it reaches from there. */
export interface Round {
  at: [number, number, number]
  size: [number, number, number]
}

/** A small sheet that lies on the front of a round shape. `mirror` turns its picture around. */
export function sticker(on: Round, [x, y]: [number, number], [wide, high]: [number, number], mirror = false): BufferGeometry {
  const parts = 8
  const [points, uvs, faces]: [number[], number[], number[]] = [[], [], []]
  for (let row = 0; row <= parts; row++) {
    for (let column = 0; column <= parts; column++) {
      const [u, v] = [column / parts, row / parts]
      const [px, py] = [x + (u - 0.5) * wide, y + (v - 0.5) * high]
      const deep = Math.sqrt(Math.max(0, 1 - (px / on.size[0]) ** 2 - (py / on.size[1]) ** 2))
      points.push(on.at[0] + px, on.at[1] + py, on.at[2] + deep * on.size[2] + 0.012)
      uvs.push(mirror ? 1 - u : u, v)
      if (row === parts || column === parts) continue
      const first = row * (parts + 1) + column
      faces.push(first, first + 1, first + parts + 1, first + 1, first + parts + 2, first + parts + 1)
    }
  }
  const geometry = new BufferGeometry()
  geometry.setAttribute('position', new Float32BufferAttribute(points, 3))
  geometry.setAttribute('uv', new Float32BufferAttribute(uvs, 2))
  geometry.setIndex(faces)
  geometry.computeVertexNormals()
  return geometry
}

/** The eyes and the mouth of one creature. */
export class Face {
  readonly meshes: Mesh[]
  private readonly eyes: Texture
  private readonly mouth: Texture

  constructor(sheet: Texture, eyes: BufferGeometry[], mouth: BufferGeometry) {
    // Both show a small part of the same sheet, which is in the memory of the graphics card only once.
    const part = () => {
      const texture = sheet.clone()
      texture.repeat.set(1 / SIDE, 1 / SIDE)
      return texture
    }
    this.eyes = part()
    this.mouth = part()
    const mesh = (geometry: BufferGeometry, map: Texture) =>
      new Mesh(geometry, withoutOutline(new MeshBasicMaterial({ map, transparent: true, depthWrite: false })))
    this.meshes = [...eyes.map((one) => mesh(one, this.eyes)), mesh(mouth, this.mouth)]
    this.show('open', 'closed')
  }

  show(eyes: Eyes, mouth: Mouth): void {
    for (const [texture, { column, row }] of [
      [this.eyes, cell({ eyes })],
      [this.mouth, cell({ mouth })],
    ] as const) {
      texture.offset.set(column / SIDE, 1 - (row + 1) / SIDE) // the sheet is measured from below
    }
  }

  dispose(): void {
    this.eyes.dispose()
    this.mouth.dispose()
    for (const { material } of this.meshes) (material as MeshBasicMaterial).dispose()
  }
}
