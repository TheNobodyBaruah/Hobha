// What is seen through the windows of the realistic room. The land and the trees are two pictures, drawn in Blender
// (`assets/blender/room/outside.py`). They stand one behind the other, so the view moves when the camera moves. The sky, the
// clouds, the mist and the birds are calculated, and the light outside slowly changes.

import { Mesh, PlaneGeometry, ShaderMaterial, type Texture, Vector3 } from 'three'
import { type Side, WALLS } from '../furniture'

interface Window {
  /** The middle of the opening, a little behind the wall. */
  at: [number, number, number]
  turn: number
  wide: number
  /** Where the sky is brightest, and how much. There is one sun, and nobody sees it: it is behind the clouds of the left window. */
  sun: [number, number, number]
  /** How far the sky is from the sun: 0 is orange, 1 is violet. */
  cool: number
  /** Only behind the back window, where its picture has one. */
  lake: number
  /** So that clouds and birds are not the same in two windows. */
  other: number
}
/** As in `SIDES` of `living.py`. */
export const WINDOWS: Record<Side, Window> = {
  back: { at: [0, 2.95, -12.24], turn: WALLS.back.turn, wide: 6.6, sun: [0.1, 0.38, 1.1], cool: 0, lake: 1, other: 0 },
  left: { at: [-14.24, 2.95, 5.8], turn: WALLS.left.turn, wide: 3.8, sun: [0.3, 0.36, 1.5], cool: 0, lake: 0, other: 0.37 },
  right: { at: [14.24, 2.95, 6.8], turn: WALLS.right.turn, wide: 3.8, sun: [0.5, 0.38, 0], cool: 0.9, lake: 0, other: 0.61 },
  front: { at: [7, 2.95, 12.24], turn: WALLS.front.turn, wide: 4.6, sun: [1.0, 0.38, 0.8], cool: 0.35, lake: 0, other: 0.83 },
}
const HIGH = 4.1

export class Outside {
  readonly mesh: Mesh<PlaneGeometry, ShaderMaterial>

  /** `simple` leaves out what costs much and is seen little: the fine clouds, the mist, the birds and the single twigs. */
  constructor(side: Side, land: Texture, trees: Texture, noise: Texture | null, simple: boolean) {
    const { at, turn, wide, sun, cool, lake, other } = WINDOWS[side]
    const material = new ShaderMaterial({
      defines: simple ? { SIMPLE: '' } : {},
      uniforms: { sun: { value: new Vector3(...sun) }, cool: { value: cool }, water: { value: lake }, other: { value: other }, time: { value: 0 }, eye: { value: new Vector3() }, late: { value: 0 }, bright: { value: 1 }, land: { value: land }, trees: { value: trees }, noise: { value: noise } },
      // Everything is measured in the window: to the right, up from the floor, and out of the wall.
      vertexShader: `varying vec3 vAt; void main() { vAt = vec3(position.x, position.y + ${at[1].toFixed(2)}, 0.0); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
      fragmentShader: `
        uniform float time, late, bright, cool, water, other; uniform vec3 eye, sun; uniform sampler2D land, trees, noise;
        varying vec3 vAt;

        /** Where the ray meets a picture that stands \`away\` metres behind the window. The horizon is at a third of it. */
        vec2 meets(vec3 way, float away, float wide, float horizon) {
          vec3 at = vAt + way * (away / max(-way.z, 0.05));
          return vec2(at.x / wide + 0.5, (at.y - horizon) / (wide * 0.75) + 0.3333);
        }

        float bird(vec2 p, float number) {
          float speed = 0.011 + 0.004 * number;
          vec2 at = vec2(fract(time * speed + number * 0.27 + other) * 1.5 - 0.25, 0.52 + 0.03 * number + 0.02 * sin(time * 0.3 + number * 2.0));
          p = (p - at) * vec2(2.0, 1.0) / (0.011 + 0.002 * number);
          float glides = smoothstep(-0.2, 0.5, sin(time * 0.5 + number * 1.9));
          float wing = (0.25 + 0.55 * sin(time * 8.0 + number) * glides) * abs(p.x) - 0.18 * p.x * p.x;
          return smoothstep(0.16, 0.04, abs(p.y - wing)) * smoothstep(1.0, 0.8, abs(p.x));
        }

        void main() {
          vec3 way = normalize(vAt - eye);
          vec2 far = meets(way, 12.0, 15.5, 0.75), near = meets(way, 4.0, 10.4, 1.75);

          // The sky: bright at the horizon, and brightest where the sun goes down.
          float up = max(far.y - 0.3333, 0.0) * 1.35;
          float west = exp(-length((far - sun.xy) * vec2(1.1, 2.6)) * 2.4);
          vec3 low = mix(vec3(1.00, 0.56, 0.30), vec3(0.86, 0.40, 0.36), late), high = mix(vec3(0.30, 0.40, 0.62), vec3(0.15, 0.18, 0.38), late);
          low = mix(low, mix(vec3(0.72, 0.50, 0.56), vec3(0.44, 0.34, 0.50), late), cool);
          vec3 sky = mix(low, high, pow(min(up, 1.0), 0.55)) + vec3(1.0, 0.52, 0.18) * west * sun.z;
          vec2 flat_ = vec2((far.x - 0.5) * 2.0, 1.0) / (up + 0.16);
          vec2 drift = vec2(time * 0.0045, time * 0.0012);
          vec2 cloud = flat_ * vec2(0.13, 0.20) + drift + other;
          #ifdef SIMPLE
            vec4 soft = texture2D(noise, cloud);
            float thick = soft.r * 0.68 + soft.g * 0.32, lit = texture2D(noise, cloud + vec2(-0.02, 0.012)).r * 0.68 + soft.g * 0.32;
          #else
            float thick = texture2D(noise, cloud).r * 0.68 + texture2D(noise, cloud * 2.7 + drift * 1.5).g * 0.32;
            float lit = texture2D(noise, cloud + vec2(-0.02, 0.012)).r * 0.68 + texture2D(noise, cloud * 2.7 + drift * 1.5 + vec2(-0.03, 0.0)).g * 0.32;
          #endif
          float cover = smoothstep(0.47, 0.66, thick) * smoothstep(0.0, 0.10, up);
          vec3 puff = mix(vec3(0.42, 0.33, 0.42), mix(vec3(1.25, 0.72, 0.48), vec3(1.02, 0.66, 0.62), cool), clamp(0.55 + (thick - lit) * 7.0, 0.0, 1.0));
          sky = mix(sky, mix(puff, puff * vec3(0.72, 0.62, 0.85), late), cover * 0.85);
          #ifndef SIMPLE
            for (int i = 0; i < 4; i++) sky *= 1.0 - 0.75 * bird(far, float(i));
          #endif

          // The land. The lake moves a little.
          float lake = water * smoothstep(0.263, 0.280, far.y) * smoothstep(0.310, 0.300, far.y) * smoothstep(0.24, 0.32, far.x) * smoothstep(0.78, 0.70, far.x);
          float ripple = texture2D(noise, vec2(far.x * 3.0, far.y * 39.0 - time * 0.06)).g - 0.5;
          vec4 ground = texture2D(land, far + vec2(0.0, ripple * 0.0066 * lake));
          ground.rgb *= mix(vec3(1.18, 1.02, 0.90), vec3(0.72, 0.68, 0.86), late) * (1.0 + ripple * 0.5 * lake);
          // Shadows of clouds go over the meadow.
          float shade = texture2D(noise, vec2(far.x * 0.5 + time * 0.006, far.y * 2.1)).r;
          ground.rgb *= mix(1.0, 0.72 + 0.62 * shade, smoothstep(0.35, 0.27, far.y));
          #ifndef SIMPLE
            float mist = texture2D(noise, vec2(far.x * 0.7 - time * 0.005, far.y * 3.3)).r;
            mist = smoothstep(0.35, 0.8, mist) * smoothstep(0.267, 0.303, far.y) * smoothstep(0.373, 0.32, far.y);
            ground.rgb = mix(ground.rgb, low * 0.85, mist * 0.45);
          #endif
          vec3 seen = mix(sky, ground.rgb, ground.a);

          // The trees near the house. The wind comes and goes, and reaches the twigs more than the trunk.
          float wind = 0.35 + 0.65 * texture2D(noise, vec2(time * 0.018, 0.3)).r;
          float loose = smoothstep(0.23, 0.50, near.y);
          #ifdef SIMPLE
            vec2 stir = vec2(0.0);
          #else
            vec2 stir = texture2D(noise, near * 3.0 + vec2(time * 0.11, time * 0.03)).rg - 0.5;
          #endif
          vec2 bend = vec2(0.006 * sin(time * 0.9 + near.x * 5.0) + 0.003 * sin(time * 2.1 + near.y * 9.0), 0.0) * wind * loose;
          vec4 tree = texture2D(trees, near + bend + stir * 0.011 * wind * loose);
          seen = mix(seen, tree.rgb * mix(vec3(1.15, 1.0, 0.86), vec3(0.62, 0.60, 0.80), late), tree.a);

          // The screen makes bright colours paler, so they begin a little stronger here.
          float grey = dot(seen, vec3(0.3, 0.6, 0.1));
          seen = max(mix(vec3(grey), seen, 1.35), 0.0);
          gl_FragColor = vec4(pow(seen, vec3(1.22)) * 0.95 * bright, 1.0);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }`,
    })
    this.mesh = new Mesh(new PlaneGeometry(wide, HIGH), material)
    this.mesh.position.set(...at)
    this.mesh.rotation.y = turn
    this.mesh.updateMatrixWorld()
  }

  show(time: number, camera: Vector3, late: number): void {
    const { uniforms } = this.mesh.material
    uniforms.time!.value = time
    uniforms.late!.value = late
    this.mesh.worldToLocal(uniforms.eye!.value.copy(camera)).y += this.mesh.position.y
  }

  dispose(): void {
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
