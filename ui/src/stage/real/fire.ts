// The fire in the realistic room. The flames are not pictures: for each dot of the screen, the shader goes a few steps
// through the fireplace, and asks at each step how hot it is there. So they never repeat, and have depth from all sides.

import {
  AdditiveBlending,
  BackSide,
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  Group,
  Mesh,
  PlaneGeometry,
  PointLight,
  ShaderMaterial,
  type Texture,
  Vector3,
} from 'three'

/** The middle of the burning logs. */
const AT = new Vector3(6.6, 0.2, -11.67)
/** Where flames can be, in metres. */
const ROOM = new Vector3(1.3, 1.2, 0.46)
const STEPS = { fine: 14, simple: 8 }
const SPARKS = 22
/** The tips of both candles on the beam. */
const CANDLES = [new Vector3(5.15, 2.655, -11.5), new Vector3(5.38, 2.565, -11.5)]
/** How strong the light is which the fire throws on everyone. */
const LIGHT = 26

const END = `
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
`

/** Never the same twice, and never a sudden change (UI-07 and the rules for flashing light). */
export const flicker = (time: number): number =>
  1 + 0.09 * Math.sin(time * 5.3 + 2 * Math.sin(time * 1.7)) + 0.05 * Math.sin(time * 9.1 + 1) + 0.06 * Math.sin(time * 2.3)

const shining = (vertexShader: string, fragmentShader: string, noise: Texture | null) =>
  new ShaderMaterial({
    uniforms: { time: { value: 0 }, noise: { value: noise }, eye: { value: new Vector3() }, bright: { value: 1 } },
    vertexShader,
    fragmentShader,
    transparent: true,
    depthWrite: false,
    blending: AdditiveBlending,
  })

const flames = (noise: Texture | null, steps: number) => {
  const material = shining(
    `varying vec3 vPlace; void main() { vPlace = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
    `
    uniform float time, bright; uniform sampler2D noise; uniform vec3 eye;
    varying vec3 vPlace;
    const vec3 HALF = vec3(${(ROOM.x / 2).toFixed(3)}, ${(ROOM.y / 2).toFixed(3)}, ${(ROOM.z / 2).toFixed(3)});

    /** How hot it is. \`p.y\` is the height over the coals. */
    float heat(vec3 p) {
      float sway = texture2D(noise, vec2(p.y * 0.30 - time * 0.33, p.z * 0.4 + 0.2)).r - 0.5;
      p.x += sway * 0.55 * p.y;
      float side = abs(p.x) / 0.56;
      float tall = (0.30 + 0.95 * texture2D(noise, vec2(p.x * 0.42 + p.z * 0.6 + 0.1, time * 0.10)).r) * (1.0 - side * side);
      float high = p.y / max(tall, 0.04);
      float tongues = texture2D(noise, vec2(p.x * 0.95 + p.z * 1.1, p.y * 0.40 - time * 0.60)).b;
      float torn = texture2D(noise, vec2(p.x * 0.8 - p.z * 0.9 + 0.37, p.y * 0.62 - time * 0.95)).g;
      float hot = 1.0 - high + (tongues - 0.62) * 2.3 * smoothstep(0.0, 0.55, high) + (torn - 0.5) * 1.5 * smoothstep(0.1, 0.9, high);
      return clamp(hot, 0.0, 1.0) * smoothstep(0.23, 0.07, abs(p.z) + 0.05 * p.y) * smoothstep(0.0, 0.06, p.y);
    }

    void main() {
      vec3 way = normalize(vPlace - eye);
      vec3 one = (-HALF - eye) / way, two = (HALF - eye) / way;
      vec3 near = min(one, two), far = max(one, two);
      float from = max(max(max(near.x, near.y), near.z), 0.0), to = min(min(far.x, far.y), far.z);
      if (to <= from) discard;
      float step_ = (to - from) / float(${steps});
      float shift = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
      vec3 sum = vec3(0.0);
      for (int i = 0; i < ${steps}; i++) {
        vec3 p = eye + way * (from + (float(i) + shift) * step_);
        float hot = heat(vec3(p.x, p.y + HALF.y, p.z));
        vec3 colour = mix(vec3(1.0, 0.13, 0.015), vec3(1.0, 0.42, 0.07), smoothstep(0.05, 0.45, hot));
        colour = mix(colour, vec3(1.0, 0.78, 0.36), smoothstep(0.4, 0.95, hot));
        sum += colour * hot * hot * step_;
      }
      gl_FragColor = vec4(sum * 17.0 * bright, 1.0);
      ${END}
    }`,
    noise,
  )
  material.side = BackSide // so that it is also seen when the camera is inside
  return material
}

const sparks = (noise: Texture | null) =>
  shining(
    `
    attribute vec3 seed; uniform float time; varying vec2 vUv; varying float vHot;
    void main() {
      vUv = position.xy;
      float clock = time * (0.22 + 0.25 * seed.y) + seed.x * 7.0;
      float way = fract(clock), turn = floor(clock);
      float luck = fract(sin(dot(vec2(turn, seed.z * 91.0), vec2(12.99, 78.23))) * 43758.5);
      vec3 at = vec3((fract(luck * 7.7) - 0.5) * 0.8, 0.15 + 1.15 * way, (fract(luck * 3.3) - 0.5) * 0.25);
      at.x += 0.10 * sin(way * 9.0 + seed.z * 20.0) * way + 0.05 * sin(way * 21.0 + seed.y * 9.0) * way;
      vHot = step(0.45, luck) * smoothstep(1.0, 0.35, way) * smoothstep(0.0, 0.08, way);
      vec4 place = modelViewMatrix * vec4(at, 1.0);
      place.xy += position.xy * (0.006 + 0.006 * seed.y);
      gl_Position = projectionMatrix * place;
    }`,
    `varying vec2 vUv; varying float vHot; void main() {
      gl_FragColor = vec4(vec3(1.0, 0.45, 0.12) * 5.0 * vHot * pow(max(1.0 - length(vUv), 0.0), 1.3), 1.0); ${END} }`,
    noise,
  )

/** The glowing coals. The dark skin on them comes and goes. */
export const coals = (noise: Texture | null) =>
  new ShaderMaterial({
    uniforms: { time: { value: 0 }, noise: { value: noise } },
    vertexShader: `varying vec3 vAt; varying vec3 vNormal; void main() {
      vAt = position; vNormal = normal; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
    fragmentShader: `uniform float time; uniform sampler2D noise; varying vec3 vAt; varying vec3 vNormal; void main() {
      float skin = texture2D(noise, vAt.xz * 2.6 + vAt.y * 1.7).g;
      float breath = texture2D(noise, vAt.xz * 0.7 + vec2(time * 0.035, -time * 0.05)).r;
      float hot = smoothstep(0.25, 0.85, skin * 0.55 + breath * 0.75 - 0.18 * normalize(vNormal).y);
      vec3 colour = mix(vec3(0.045, 0.030, 0.028), vec3(1.0, 0.16, 0.02), smoothstep(0.0, 0.55, hot));
      gl_FragColor = vec4(mix(colour, vec3(1.0, 0.55, 0.16), smoothstep(0.55, 1.0, hot)) * (0.7 + 2.2 * hot), 1.0); ${END} }`,
  })

const candle = (noise: Texture | null) =>
  shining(
    `uniform float time; varying vec2 vUv; void main() {
      vUv = position.xy; vec4 place = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
      place.xy += position.xy * vec2(0.13, 0.13); gl_Position = projectionMatrix * place; }`,
    `uniform float time; varying vec2 vUv; void main() {
      vec2 p = vUv * 0.13; p.x += 0.10 * sin(time * 3.1) * max(p.y + 0.02, 0.0);
      float y = (p.y + 0.032) / 0.07;
      float wide = 0.0105 * sqrt(max(y, 0.0)) * max(1.0 - y, 0.0) * 2.2;
      float flame = smoothstep(wide, wide * 0.35, abs(p.x)) * step(0.0, y) * step(y, 1.0);
      float halo = exp(-length(vUv) * 5.0) * smoothstep(1.0, 0.5, length(vUv));
      gl_FragColor = vec4(mix(vec3(1.0, 0.5, 0.14), vec3(1.0, 0.86, 0.55), smoothstep(0.9, 0.2, y)) * flame * 3.0 + vec3(1.0, 0.45, 0.14) * halo * 0.5, 1.0); ${END} }`,
    noise,
  )

/** The air in front of the fire shines a little. This is cheaper than to blur the whole picture. */
const halo = (noise: Texture | null) =>
  shining(
    `varying vec2 vUv; void main() { vUv = position.xy; vec4 place = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
      place.xy += position.xy * vec2(1.5, 1.25); gl_Position = projectionMatrix * place; }`,
    `uniform float time; varying vec2 vUv; void main() {
      float away = length(vUv); gl_FragColor = vec4(vec3(1.0, 0.36, 0.10) * 0.20 * pow(max(1.0 - away, 0.0), 2.2), 1.0); ${END} }`,
    noise,
  )

function squares(count: number): BufferGeometry {
  const [places, seeds, order]: [number[], number[], number[]] = [[], [], []]
  for (let i = 0; i < count; i++) {
    for (const [x, y] of [[-1, -1], [1, -1], [1, 1], [-1, 1]] as const) {
      places.push(x, y, 0)
      seeds.push((i * 0.618) % 1, (i * 0.7549) % 1, (i * 0.5698) % 1)
    } // prettier-ignore
    order.push(...[0, 1, 2, 0, 2, 3].map((one) => i * 4 + one))
  }
  const shape = new BufferGeometry()
  shape.setAttribute('position', new BufferAttribute(new Float32Array(places), 3))
  shape.setAttribute('seed', new BufferAttribute(new Float32Array(seeds), 3))
  return shape.setIndex(order)
}

export class Fire {
  readonly group = new Group()
  /** It lights only the creatures. What falls on the room was calculated before. */
  readonly light = new PointLight(0xff8036, LIGHT, 16, 1.7)
  private readonly flames: Mesh<BoxGeometry, ShaderMaterial>
  private readonly materials: ShaderMaterial[]

  constructor(noise: Texture | null, simple: boolean) {
    this.flames = new Mesh(new BoxGeometry(ROOM.x, ROOM.y, ROOM.z), flames(noise, simple ? STEPS.simple : STEPS.fine))
    this.flames.position.copy(AT).setY(AT.y + ROOM.y / 2)
    const spark = new Mesh(squares(SPARKS), sparks(noise))
    spark.position.copy(AT)
    const air = new Mesh(new PlaneGeometry(2, 2), halo(noise))
    air.position.copy(AT).add(new Vector3(0, 0.45, 0.75))
    const wick = candle(noise)
    const tips = CANDLES.map((at) => {
      const tip = new Mesh(new PlaneGeometry(2, 2), wick)
      tip.position.copy(at)
      return tip
    })
    this.light.position.copy(AT).add(new Vector3(0, 0.75, 0.85))
    this.group.add(this.flames, spark, air, ...tips)
    for (const one of [spark, air, ...tips]) one.frustumCulled = false
    this.materials = [this.flames.material, spark.material, air.material, wick]
  }

  show(time: number, camera: Vector3): number {
    const now = flicker(time)
    for (const { uniforms } of this.materials) uniforms.time!.value = time
    this.flames.material.uniforms.eye!.value.copy(camera).sub(this.flames.position)
    this.light.intensity = LIGHT * now
    return now
  }

  bright(times: number): void {
    this.flames.material.uniforms.bright!.value = times
  }

  dispose(): void {
    for (const one of this.materials) one.dispose()
    this.group.traverse((one) => one instanceof Mesh && one.geometry.dispose())
  }
}
