// The surfaces of the realistic room. Their light was calculated in Blender (`assets/blender/room/living.py`): one
// picture holds what the evening and the lamps give, and another what the fire gives. So the room looks as if light
// came from everywhere, and the graphics card only has to read two pictures. The light of the fire can still flicker.

import { Color, MeshStandardMaterial, type Texture, Vector2, Vector3 } from 'three'

/** What the numbers in the two pictures of light have to be multiplied with. The same as `MOST` in `living.py`. */
const MOST = { evening: '2.0', fire: '4.0' }
/** The middle of the picture of reflections, and the walls which it shows. */
export const MIRROR = new Vector3(0, 2.2, -2)
const WALLS = { from: 'vec3(-14.0, 0.0, -12.0)', to: 'vec3(14.0, 13.0, 12.0)' }

/** How strong both lights are now. All surfaces share these. */
export const lights = { evening: { value: new Color(1, 1, 1) }, fire: { value: new Color(1, 0.42, 0.13) } }

interface Surface {
  rough: number
  metal?: number
  /** How deep the bumps are. */
  deep?: number
}
const SURFACES: Record<string, Surface> = {
  planks: { rough: 0.36, deep: 0.5 },
  oak: { rough: 0.42, deep: 0.5 },
  plaster: { rough: 0.85 },
  stone: { rough: 0.55, deep: 0.7 },
  weave: { rough: 0.95, deep: 0.8 },
  carpet: { rough: 1 },
  clay: { rough: 0.9, deep: 1 },
  leaf: { rough: 0.5 },
  metal: { rough: 0.32, metal: 1 },
  bark: { rough: 0.95, deep: 1 },
}
/** Surfaces that have no pictures of their own. */
const SAME: Record<string, string> = { bark: 'oak' }

const BEGIN = `
  vec3 geometryPosition = -vViewPosition;
  vec3 geometryNormal = normal;
  vec3 geometryViewDir = normalize(vViewPosition);
  vec3 geometryClearcoatNormal = vec3(0.0);
  float dotNVms = saturate(dot(geometryNormal, geometryViewDir));
  material.dfg = textureLod(dfgLUT, vec2(material.roughness, dotNVms), 0.0).rg;
  vec3 irradiance = vec3(0.0), radiance = vec3(0.0), clearcoatRadiance = vec3(0.0);
`
/** The reflection is looked up where the ray meets a wall. Without this, a window in the floor would be elsewhere. */
const MAPS = `
  vec3 evening = texture2D(lightMap, vLightMapUv).rgb;
  vec3 fire = texture2D(fireMap, vLightMapUv).rgb;
  vec3 fallen = evening * evening * ${MOST.evening} * eveningLight * mix(0.42, 1.0, getShadowMask()) + fire * fire * ${MOST.fire} * fireLight;
  irradiance += PI * fallen;
  #if defined(USE_ENVMAP) && !defined(PLAIN)
    vec3 place = ((vec4(geometryPosition, 1.0) - viewMatrix[3]) * viewMatrix).xyz;
    vec3 way = normalize(mix(reflect(-geometryViewDir, geometryNormal), geometryNormal, pow4(material.roughness)));
    way = transformDirectionByInverseViewMatrix(way, viewMatrix);
    vec3 walls = (mix(${WALLS.from}, ${WALLS.to}, step(0.0, way)) - place) / way;
    vec3 seen = place + way * min(min(walls.x, walls.y), walls.z) - mirror;
    float open = clamp(dot(fallen, vec3(1.3)) + 0.1, 0.0, 1.0);
    radiance += textureLod(envMap, envMapRotation * seen, roughnessToMip(material.roughness)).rgb * envMapIntensity * open;
  #endif
`

export interface Lit {
  evening: Texture
  fire: Texture
}

/** One surface of the room. The lights of the stage do not touch it, but creatures throw their shadow on it. A plain one has no
 * bumps and mirrors nothing, which is much less work for the graphics card. */
export function surface(kind: string, picture: (name: string) => Texture | undefined, { evening, fire }: Lit, plain = false): MeshStandardMaterial {
  const { rough, metal = 0, deep = 0 } = SURFACES[kind] ?? { rough: 0.8 }
  const from = SAME[kind] ?? kind
  const material = new MeshStandardMaterial({
    name: kind,
    vertexColors: true,
    roughness: rough,
    metalness: plain ? 0 : metal, // metal without anything to mirror is black
    map: picture(from) ?? null,
    normalMap: (!plain && picture(`${from}-relief`)) || null,
    normalScale: new Vector2(deep, deep),
    lightMap: evening,
  })
  if (plain) material.defines = { ...material.defines, PLAIN: '' }
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, {
      fireMap: { value: fire },
      eveningLight: lights.evening,
      fireLight: lights.fire,
      mirror: { value: MIRROR },
    })
    const join = (at: string, more: string) => {
      if (!shader.fragmentShader.includes(at)) throw new Error(`three.js has no ${at} any more`)
      shader.fragmentShader = shader.fragmentShader.replace(at, more)
    }
    join('#include <common>', '#include <common>\nuniform sampler2D fireMap; uniform vec3 eveningLight, fireLight, mirror;')
    join('#include <shadowmap_pars_fragment>', '#include <shadowmap_pars_fragment>\n#include <shadowmask_pars_fragment>')
    join('#include <lights_fragment_begin>', BEGIN)
    join('#include <lights_fragment_maps>', MAPS)
  }
  material.customProgramCacheKey = () => 'room'
  return material
}

/** What creatures are made of. A finer model is painted steel that has been used for years: the paint is worn, and the
 * bare steel has stains. The pattern goes around the shape, so the model needs no pictures of its own. */
export function creatureSurface(kind: string, fine: boolean, noise: Texture | null): MeshStandardMaterial {
  const [roughness, metalness, mirrors] =
    kind === 'glass' ? [0.07, 0, 2.2] : kind === 'steel' ? [0.3, 1, 1.6] : kind === 'rubber' ? [0.82, 0, 0.8] : fine ? [0.42, 0.45, 1.3] : [0.62, 0, 1.1]
  const material = new MeshStandardMaterial({ vertexColors: true, roughness, metalness, envMapIntensity: mirrors })
  if (!fine || !noise || kind === 'glass') return material
  material.onBeforeCompile = (shader) => {
    shader.uniforms.stains = { value: noise }
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec3 vRest; varying vec3 vRestNormal;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvRest = position; vRestNormal = normal;')
    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
        uniform sampler2D stains; varying vec3 vRest; varying vec3 vRestNormal;
        vec3 around(float scale) {
          vec3 much = pow(abs(normalize(vRestNormal)), vec3(4.0));
          much /= much.x + much.y + much.z;
          return texture2D(stains, vRest.zy * scale).rgb * much.x + texture2D(stains, vRest.xz * scale).rgb * much.y + texture2D(stains, vRest.xy * scale).rgb * much.z;
        }`,
      )
      .replace(
        '#include <metalnessmap_fragment>',
        `#include <metalnessmap_fragment>
        vec3 large = around(1.1), small_ = around(4.3);
        float stain = large.r * 0.6 + small_.g * 0.4;
        float worn = smoothstep(0.60, 0.68, large.g * 0.55 + small_.b * 0.45);
        float line = smoothstep(0.80, 0.86, texture2D(stains, vec2(vRest.x * 9.0 + vRest.z * 7.0, vRest.y * 0.9 + vRest.x * 2.0)).b) * 0.6;
        diffuseColor.rgb *= 0.74 + 0.5 * stain;
        ${kind === 'skin' ? 'diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.42, 0.40, 0.38), max(worn, line) * 0.55); metalnessFactor = mix(metalnessFactor, 1.0, max(worn, line) * 0.8);' : ''}
        roughnessFactor = clamp(roughnessFactor + (stain - 0.5) * 0.55 - 0.10 * worn, 0.08, 1.0);`,
      )
  }
  material.customProgramCacheKey = () => `worn ${kind}`
  return material
}
