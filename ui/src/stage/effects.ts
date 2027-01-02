// What is seen around somebody who uses a tool (STG-05): a globe over the head for the web, and for all other tools a
// light in which the creature floats. Nothing of it is drawn while nobody uses a tool.

import {
  AdditiveBlending,
  BufferAttribute,
  BufferGeometry,
  Color,
  Group,
  Mesh,
  PlaneGeometry,
  RepeatWrapping,
  ShaderMaterial,
  SphereGeometry,
  SRGBColorSpace,
  type Texture,
  TextureLoader,
  TorusGeometry,
  Vector2,
} from 'three'
import earthFile from '../../../assets/room/earth.jpg'
import noiseFile from '../../../assets/room/noise.jpg'
import { towards } from './lives'
import { withoutOutline } from './toon'

/** How large the globe is, and how far its middle is above the head, in metres. */
const GLOBE = 0.25
const ABOVE = 0.44
/** How much room it takes between the head and the name. */
export const GLOBE_HIGH = 0.72
const MOTES = 34

const pictures: { earth: Texture | null; noise: Texture | null } = { earth: null, noise: null }

/** Reads the two pictures once. It never fails: without them there is no globe, and the light has no pattern. */
export async function loadEffects(
  load: (from: string) => Promise<Texture> = (from) => new TextureLoader().loadAsync(from),
): Promise<void> {
  if (pictures.earth && pictures.noise) return
  try {
    const [earth, noise] = await Promise.all([load(earthFile), load(noiseFile)])
    earth.colorSpace = SRGBColorSpace
    earth.anisotropy = 4
    earth.wrapS = noise.wrapS = noise.wrapT = RepeatWrapping
    Object.assign(pictures, { earth, noise })
  } catch (error) {
    console.error('the pictures for the tools could not be read', error)
  }
}
export const effectPictures = (): Texture[] => Object.values(pictures).filter((one) => one !== null)
export const noisePicture = (): Texture | null => pictures.noise

const END = `
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
`
const PLACE = `
  varying vec2 vUv;
  varying vec3 vNormal;
  varying vec3 vPlace;
  void main() {
    vUv = uv;
    vNormal = normalMatrix * normal;
    vec4 place = modelViewMatrix * vec4(position, 1.0);
    vPlace = place.xyz;
    gl_Position = projectionMatrix * place;
  }
`
/** A flat shape that always looks at the camera. `back` moves it behind what it stands for. */
const FACING = `
  uniform vec2 size;
  uniform float back;
  varying vec2 vUv;
  void main() {
    vUv = uv * 2.0 - 1.0;
    vec4 middle = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
    middle.xy += position.xy * size;
    middle.z -= back;
    gl_Position = projectionMatrix * middle;
  }
`

const light = (colour: Color, vertexShader: string, fragmentShader: string, more: Record<string, unknown> = {}) =>
  withoutOutline(
    new ShaderMaterial({
      uniforms: {
        time: { value: 0 },
        strength: { value: 0 },
        colour: { value: colour },
        noise: { value: pictures.noise },
        ...Object.fromEntries(Object.entries(more).map(([name, value]) => [name, { value }])),
      },
      vertexShader,
      fragmentShader: `uniform float time, strength; uniform vec3 colour; uniform sampler2D noise;\n${fragmentShader}`,
      transparent: true,
      depthWrite: false,
      blending: AdditiveBlending,
      toneMapped: false,
    }),
  )

/** The Earth, as a ball that the sun lights from one side, with clouds that drift and blue air around it. */
function earth(): ShaderMaterial {
  return withoutOutline(
    new ShaderMaterial({
      uniforms: { time: { value: 0 }, map: { value: pictures.earth }, noise: { value: pictures.noise } },
      vertexShader: PLACE,
      fragmentShader: `
        uniform float time; uniform sampler2D map, noise;
        varying vec2 vUv; varying vec3 vNormal; varying vec3 vPlace;
        void main() {
          vec3 n = normalize(vNormal), v = normalize(-vPlace), sun = normalize(vec3(-0.55, 0.5, 0.67));
          vec3 ground = texture2D(map, vUv).rgb;
          vec2 sky = vUv * vec2(2.0, 1.0) + vec2(time * 0.006, 0.0);
          float cloud = texture2D(noise, sky + 0.12 * texture2D(noise, sky * 2.0).gb).r;
          cloud = smoothstep(0.50, 0.72, cloud) * 0.9;
          float sea = smoothstep(0.01, 0.06, ground.b - ground.r);
          float day = smoothstep(-0.25, 0.85, dot(n, sun));
          float shine = pow(max(dot(reflect(-sun, n), v), 0.0), 24.0) * sea * (1.0 - cloud);
          vec3 light = mix(vec3(0.10, 0.14, 0.24), vec3(1.55, 1.48, 1.38), day);
          float rim = pow(1.0 - max(dot(n, v), 0.0), 2.4);
          gl_FragColor = vec4(mix(ground * 1.25, vec3(0.92), cloud) * light + shine * 0.7 + rim * vec3(0.16, 0.45, 1.0) * (0.35 + day), 1.0);
          ${END}
        }`,
      toneMapped: false,
    }),
  )
}

/** Small lights that rise around the creature. Each one is a square with a number of its own. */
function motes(): BufferGeometry {
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const // prettier-ignore
  const [places, seeds, order]: [number[], number[], number[]] = [[], [], []]
  for (let i = 0; i < MOTES; i++) {
    for (const [x, y] of corners) {
      places.push(x, y, 0)
      seeds.push((i * 0.618) % 1, (i * 0.7549) % 1, (i * 0.5698) % 1)
    }
    order.push(...[0, 1, 2, 0, 2, 3].map((one) => i * 4 + one))
  }
  const shape = new BufferGeometry()
  shape.setAttribute('position', new BufferAttribute(new Float32Array(places), 3))
  shape.setAttribute('seed', new BufferAttribute(new Float32Array(seeds), 3))
  return shape.setIndex(order)
}

/** Everything around one creature. It is made when the creature uses its first tool. */
export class Effects {
  readonly group = new Group()
  /** From 0 to 1: how much there is of each. */
  globe = 0
  lift = 0
  private readonly world = new Group()
  private readonly ball: Mesh
  private readonly rings: Mesh[]
  private readonly aura = new Group()
  private readonly materials: ShaderMaterial[]

  constructor(colour: number) {
    const blue = new Color(0x4fa8ff)
    const own = new Color(colour)
    const ground = earth()
    const air = light(blue, FACING, `varying vec2 vUv; void main() {
      float away = length(vUv) * 1.9;
      float glow = exp(-max(away - 1.0, 0.0) * 5.0) * smoothstep(1.9, 1.3, away);
      gl_FragColor = vec4(colour * glow * 0.75 * strength, 1.0); ${END} }`, { size: new Vector2(1.9, 1.9).multiplyScalar(GLOBE), back: 0.02 }) // prettier-ignore
    const orbit = light(blue.clone().lerp(new Color(0xffffff), 0.35), PLACE, `varying vec2 vUv; void main() {
      float trail = pow(fract(vUv.x - time * 0.32), 5.0) + 0.16;
      gl_FragColor = vec4(colour * trail * strength, 1.0); ${END} }`) // prettier-ignore
    this.ball = new Mesh(new SphereGeometry(GLOBE, 48, 32), ground)
    this.ball.visible = pictures.earth !== null
    const ring = new TorusGeometry(GLOBE * 1.34, 0.006, 6, 72)
    this.rings = [[1.25, 0.25], [1.75, -0.5]].map(([x, y]) => {
      const mesh = new Mesh(ring, orbit)
      mesh.rotation.set(x!, y!, 0)
      return mesh
    }) // prettier-ignore
    this.rings[1]!.scale.setScalar(1.12)
    this.world.add(new Mesh(new PlaneGeometry(2, 2), air), this.ball, ...this.rings)

    const around = light(own, FACING, `varying vec2 vUv; void main() {
      float side = vUv.x * (1.15 + 0.25 * vUv.y);
      float body = exp(-3.2 * side * side - 2.3 * vUv.y * vUv.y) * smoothstep(1.0, 0.55, length(vUv));
      float streaks = texture2D(noise, vec2(vUv.x * 0.5, vUv.y * 0.16 - time * 0.22)).g;
      float wisps = texture2D(noise, vec2(vUv.x * 0.8 + 0.3, vUv.y * 0.3 - time * 0.34)).b;
      gl_FragColor = vec4(colour * body * (0.35 + 1.1 * streaks * wisps * 1.6) * strength, 1.0); ${END} }`, { size: new Vector2(1.0, 1.25), back: 0.42 }) // prettier-ignore
    const below = light(own, PLACE, `varying vec2 vUv; void main() {
      float away = length(vUv * 2.0 - 1.0);
      float wave = fract(away * 1.6 - time * 0.55);
      float ring = smoothstep(0.0, 0.25, wave) * smoothstep(0.75, 0.25, wave);
      gl_FragColor = vec4(colour * (0.26 * exp(-4.0 * away * away) + 0.34 * ring) * smoothstep(1.0, 0.45, away) * strength, 1.0); ${END} }`) // prettier-ignore
    const rising = light(own.clone().lerp(new Color(0xffffff), 0.45), `
      attribute vec3 seed; uniform float time; varying vec2 vUv; varying float vShown;
      void main() {
        vUv = position.xy;
        float way = fract(seed.x + time * (0.16 + 0.22 * seed.y));
        float turn = 6.2832 * seed.z + time * (0.5 + seed.y) + way * 1.5, out_ = 0.42 + 0.3 * seed.y - 0.12 * way;
        vec4 place = modelViewMatrix * vec4(out_ * cos(turn), 0.1 + 1.85 * way, out_ * sin(turn), 1.0);
        vShown = smoothstep(0.0, 0.15, way) * smoothstep(1.0, 0.6, way);
        place.xy += position.xy * (0.010 + 0.015 * seed.x);
        gl_Position = projectionMatrix * place;
      }`, `varying vec2 vUv; varying float vShown; void main() {
      gl_FragColor = vec4(colour * pow(max(1.0 - length(vUv), 0.0), 1.6) * 1.7 * vShown * strength, 1.0); ${END} }`) // prettier-ignore
    const halo = new Mesh(new PlaneGeometry(2, 2), around)
    halo.position.y = 1.0
    const floor = new Mesh(new PlaneGeometry(1.7, 1.7), below)
    floor.rotation.x = -Math.PI / 2
    floor.position.y = 0.48 // just over the stool
    this.aura.add(halo, floor, new Mesh(motes(), rising))
    this.materials = [ground, air, orbit, around, below, rising]
    this.group.add(this.world, this.aura)
    this.group.traverse((one) => {
      one.frustumCulled = false // these shaders put the corners somewhere else
      if (one instanceof Mesh && one.material !== ground) one.renderOrder = 2
    })
    this.show(0, 0)
  }

  /** Goes a part of the way to what is wanted. Afterwards, `globe` and `lift` say how far it is. */
  move(wanted: { globe: boolean; lift: boolean }, seconds: number): void {
    this.globe = near(towards(this.globe, wanted.globe ? 1 : 0, seconds, 6), wanted.globe)
    this.lift = near(towards(this.lift, wanted.lift ? 1 : 0, seconds, 4), wanted.lift)
  }

  /** `time` stands still for people who want less movement (UI-07). `head` is the highest point of the creature. */
  show(time: number, head: number, lifted = 0): void {
    for (const { uniforms } of this.materials) uniforms.time!.value = time
    const [, air, orbit, ...rest] = this.materials
    for (const one of [air!, orbit!]) one.uniforms.strength!.value = this.globe
    for (const one of rest) one.uniforms.strength!.value = this.lift
    this.world.visible = this.globe > 0
    this.world.position.y = head + ABOVE - 0.2 * (1 - this.globe)
    this.world.scale.setScalar(Math.max(0.01, this.globe))
    this.world.rotation.z = -0.3 // the Earth does not stand straight
    this.ball.rotation.y = -1.2 + time * 0.9
    for (const [i, ring] of this.rings.entries()) ring.rotation.z = time * (i ? -0.5 : 0.4)
    this.aura.visible = this.lift > 0
    this.aura.children[0]!.position.y = 0.95 + lifted
  }

  /** Both are there for one picture, so that the graphics card gets ready for them before somebody uses a tool. */
  warm(): this {
    this.world.visible = this.aura.visible = true
    return this
  }

  dispose(): void {
    for (const one of this.materials) one.dispose()
    this.group.traverse((one) => one instanceof Mesh && one.geometry.dispose())
  }
}

const near = (value: number, on: boolean) => (on ? (value > 0.995 ? 1 : value) : value < 0.005 ? 0 : value)
