// The realistic living room, a trial for M9.5. Everything in this folder is read only when somebody wants this look, so
// the drawn look stays as it is.

import {
  ACESFilmicToneMapping,
  Box3,
  CanvasTexture,
  CircleGeometry,
  Color,
  DirectionalLight,
  Group,
  HemisphereLight,
  LatheGeometry,
  LinearFilter,
  Mesh,
  MeshBasicMaterial,
  MeshStandardMaterial,
  type Object3D,
  PCFShadowMap,
  PlaneGeometry,
  PMREMGenerator,
  RepeatWrapping,
  type Scene,
  ShaderMaterial,
  SRGBColorSpace,
  type Texture,
  TextureLoader,
  Vector2,
  type Vector3,
  type WebGLRenderer,
  type WebGLRenderTarget,
} from 'three'
import { noisePicture } from '../effects'
import type { Who } from '../cast'
import { inTheWay } from '../furniture'
import { read as model, type Solid } from '../model'
import { SKETCH, sketch } from '../pictures'
import type { Place } from '../seats'
import { coals, Fire } from './fire'
import { Outside } from './outside'
import { creatureSurface, lights, MIRROR, surface } from './surfaces'

const files = import.meta.glob<string>('../../../../assets/room/*.{jpg,webp,glb}', { query: '?url', import: 'default', eager: true })
const FILES = Object.fromEntries(Object.entries(files).map(([path, file]) => [path.slice(path.lastIndexOf('/') + 1).split('.')[0]!, file]))

/** These hold colours. All others hold numbers. */
const COLOURS = ['planks', 'oak', 'plaster', 'stone', 'weave', 'carpet', 'clay', 'land', 'trees']
/** These lie flat, and get shadows. */
const SHADED = ['shell', 'carpet', 'table']
/** These hang on the wall or lie on the floor, so the camera never runs into them. */
const FIXED = ['shell', 'room', 'carpet', 'table']
/** How long the light outside needs to change and to come back, in seconds. */
const EVENING = 300

async function read(name: string): Promise<[string, Texture]> {
  const picture = await new TextureLoader().loadAsync(FILES[name]!)
  if (COLOURS.includes(name)) picture.colorSpace = SRGBColorSpace
  const light = /-(evening|fire)$/.test(name)
  if (light) {
    picture.channel = 1
    picture.flipY = false // as in the file of the shape
    picture.generateMipmaps = false // smaller ones would mix pieces that only lie beside each other
    picture.minFilter = LinearFilter
  } else if (!['land', 'trees'].includes(name)) picture.wrapS = picture.wrapT = RepeatWrapping
  picture.anisotropy = light ? 1 : 8
  return [name, picture]
}

export async function openRealRoom(): Promise<RealRoom> {
  const names = Object.keys(FILES).filter((name) => !['living', 'clankcub-fine', 'earth', 'noise'].includes(name))
  const shape = async (name: string) => model(await (await fetch(FILES[name]!)).arrayBuffer())
  const [living, bear, ...pictures] = await Promise.all([shape('living'), shape('clankcub-fine'), ...names.map(read)])
  return new RealRoom(living, bear, new Map(pictures))
}

export class RealRoom {
  readonly group = new Group()
  readonly background = new Color(0x2a2522)
  private readonly fire: Fire
  private readonly outside: Outside
  private readonly coals: ShaderMaterial
  private readonly free: { box: Box3; parts: Object3D[] }[] = []
  private readonly materials = new Map<string, MeshStandardMaterial>()
  private reflections: WebGLRenderTarget | null = null
  private readonly stool: LatheGeometry
  private readonly shade: MeshBasicMaterial
  private readonly lamp = new MeshBasicMaterial()

  constructor(
    model: Group,
    private readonly bear: Group,
    private readonly pictures: Map<string, Texture>,
  ) {
    const noise = noisePicture()
    this.coals = coals(noise)
    const lamp = this.lamp
    model.updateMatrixWorld(true)
    for (const piece of [...model.children]) {
      const name = piece.name.replace('_shine', '')
      piece.traverse((one) => {
        if (!(one instanceof Mesh)) return
        const kind = (one.material as { name: string }).name
        const from = piece.name === 'shell' ? 'shell' : 'things'
        if (kind === 'ember') one.material = this.coals
        else if (kind === 'glow') one.material = lamp
        else one.material = this.surface(kind, from)
        one.receiveShadow = SHADED.includes(name)
      })
      if (!FIXED.includes(name)) {
        const known = this.free.find(({ parts }) => parts.some((part) => part.name.replace('_shine', '') === name))
        if (known) known.parts.push(piece)
        else this.free.push({ box: new Box3().setFromObject(piece), parts: [piece] })
      }
    }
    this.fire = new Fire(noise)
    this.outside = new Outside(pictures.get('land')!, pictures.get('trees')!, noise)
    this.group.add(model, this.fire.group, this.outside.mesh, ...this.hung(), ...this.lamps())

    this.stool = new LatheGeometry(
      [[0, 0.02], [0.27, 0.02], [0.29, 0.05], [0.27, 0.12], [0.285, 0.36], [0.34, 0.39], [0.352, 0.41], [0.352, 0.44], [0.335, 0.458], [0, 0.46]].map(([x, y]) => new Vector2(x, y)), 40) // prettier-ignore
    this.shade = new MeshBasicMaterial({ map: shadeUnder(), transparent: true, depthWrite: false, color: 0x000000 })
  }

  /** What a creature is made of. The lamps of the stage light it, and the room is mirrored in it. */
  solid = (who: Who): Solid => {
    const fine = this.modelOf(who) !== undefined
    return (kind) => creatureSurface(kind, fine, noisePicture())
  }

  /** The finer model of a creature, if there is one. In the trial there is only one. */
  modelOf = (who: Who): Group | undefined => (who === 'clankcub' ? this.bear : undefined)

  prepare(renderer: WebGLRenderer, scene: Scene, camera: Vector3): void {
    renderer.toneMapping = ACESFilmicToneMapping
    renderer.toneMappingExposure = 1.15
    if (renderer.shadowMap.enabled) renderer.shadowMap.type = PCFShadowMap
    this.show(0, camera)
    // In a real room, a window and a lamp are many times as bright as a wall. On the screen they cannot be, but what
    // is mirrored in the floor looks right only if they are.
    this.lit(6)
    const mirror = new PMREMGenerator(renderer)
    this.reflections = mirror.fromScene(scene, 0, 0.1, 60, { position: MIRROR })
    this.lit(1)
    mirror.dispose()
    scene.environment = this.reflections.texture
  }

  /** `time` in seconds. It stands still for people who want less movement (UI-07). */
  show(time: number, camera: Vector3): void {
    const late = 0.5 - 0.5 * Math.cos((time / EVENING) * 2 * Math.PI)
    const burns = this.fire.show(time, camera)
    lights.fire.value.setRGB(1, 0.42, 0.13).multiplyScalar(burns)
    lights.evening.value.setRGB(1 - 0.1 * late, 1 - 0.13 * late, 1 - 0.07 * late)
    this.outside.show(time, camera, late)
    this.coals.uniforms.time!.value = time
  }

  makeWay(camera: Vector3): void {
    for (const { box, parts } of this.free) {
      const visible = !inTheWay(box, camera)
      for (const part of parts) part.visible = visible
    }
  }

  stools(places: Place[]): Mesh[] {
    const oak = new MeshStandardMaterial({ map: this.pictures.get('oak') ?? null, color: 0xb98a5e, roughness: 0.5 })
    return places.flatMap(({ x, z }) => {
      const stool = new Mesh(this.stool.clone(), oak)
      stool.position.set(x, 0, z)
      stool.castShadow = stool.receiveShadow = true
      const shade = new Mesh(new CircleGeometry(0.62, 24), this.shade)
      shade.rotation.x = -Math.PI / 2
      shade.position.set(x, 0.027, z)
      return [stool, shade]
    })
  }

  dispose(): void {
    this.fire.dispose()
    this.outside.dispose()
    this.reflections?.dispose()
    this.stool.dispose()
    for (const one of this.materials.values()) one.dispose()
    for (const one of this.pictures.values()) one.dispose()
    this.group.traverse((one) => one instanceof Mesh && one.geometry.dispose())
  }

  private lit(times: number): void {
    this.lamp.color.set(0xffc98a).multiplyScalar(1.5 * times)
    this.outside.mesh.material.uniforms.bright!.value = times
    this.fire.bright(times)
  }

  private surface(kind: string, from: string): MeshStandardMaterial {
    const name = `${kind} ${from}`
    const lit = { evening: this.pictures.get(`${from}-evening`)!, fire: this.pictures.get(`${from}-fire`)! }
    const made = this.materials.get(name) ?? surface(kind, (picture) => this.pictures.get(picture), lit)
    this.materials.set(name, made)
    return made
  }

  /** The owner's drawing, over the fire. */
  private hung(): Mesh[] {
    const drawing = sketch()
    if (!drawing) return []
    const mesh = new Mesh(new PlaneGeometry(2 * SKETCH, 2), new MeshBasicMaterial({ map: drawing, color: 0x9a8f80 }))
    mesh.position.set(6.6, 3.42, -11.52)
    return [mesh]
  }

  /** What lights the creatures: the lamp over the table, the window behind them, and the fire. */
  private lamps(): Object3D[] {
    const over = new DirectionalLight(0xffe6c7, 2.6)
    over.position.set(1.5, 9, 5)
    over.castShadow = true
    over.shadow.mapSize.set(1024, 1024)
    over.shadow.radius = 4
    over.shadow.bias = -0.0005
    over.shadow.normalBias = 0.03
    Object.assign(over.shadow.camera, { left: -7, right: 7, top: 7, bottom: -7, near: 1, far: 25 })
    const window = new DirectionalLight(0xffb48c, 1.3)
    window.position.set(-1, 4.5, -12)
    return [over, window, new HemisphereLight(0xd9d6e6, 0x6b4a34, 0.22), this.fire.light]
  }
}

/** Soft dark under a stool. */
function shadeUnder(): Texture {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 64
  const pen = canvas.getContext('2d')!
  const round = pen.createRadialGradient(32, 32, 10, 32, 32, 32)
  round.addColorStop(0, 'rgba(0, 0, 0, 0.55)')
  round.addColorStop(0.45, 'rgba(0, 0, 0, 0.34)')
  round.addColorStop(1, 'rgba(0, 0, 0, 0)')
  pen.fillStyle = round
  pen.fillRect(0, 0, 64, 64)
  return new CanvasTexture(canvas)
}
