// What the characters of the realistic look are made of (STG-16). Each kind of surface in a finer model has its recipe here.
// The pictures go around the shape from three sides, so the models need no places on a picture of their own.

import { MeshStandardMaterial, type Texture } from 'three'

/** `stains` is soft noise. The others are made by `assets/blender/fine/skins.py`: red and green say where a bump leans, blue how high it is. */
export type SkinPicture = 'stains' | 'wet' | 'rock' | 'velvet'
export type SkinPictures = Partial<Record<SkinPicture, Texture>>

interface Skin {
  rough: number
  metal?: number
  /** How strongly the room is mirrored in it. */
  mirrors: number
  /** Its bumps: which picture, how often it is repeated in one metre, and how deep they are. */
  bumps?: [picture: Exclude<SkinPicture, 'stains'>, often: number, deep: number]
  /** Changes `diffuseColor`, `roughnessFactor` and `metalnessFactor`. `high` is how high the bump is, from 0 to 1. */
  colour?: string
  /** Changes `reflectedLight` after all lights are counted. */
  light?: string
  /** It uses the noise. */
  stained?: boolean
  /** It does not light up when its character floats or is hit: black glass would turn grey. */
  dark?: boolean
  /** While its character floats, its colour gets brighter and no white is added. So dark places stay dark. All skins with bumps do this. */
  deep?: boolean
  /** One sees through it, and it throws no shadow. */
  thin?: boolean
}

/** Paint and steel that have been used for years: the paint is worn, and the bare steel has stains. */
const worn = (paint: boolean) => `
  vec3 large = around(stains, 1.1), small_ = around(stains, 4.3);
  float stain = large.r * 0.6 + small_.g * 0.4;
  float worn = smoothstep(0.60, 0.68, large.g * 0.55 + small_.b * 0.45);
  float line = smoothstep(0.80, 0.86, texture2D(stains, vec2(vRest.x * 9.0 + vRest.z * 7.0, vRest.y * 0.9 + vRest.x * 2.0)).b) * 0.6;
  diffuseColor.rgb *= 0.74 + 0.5 * stain;
  ${paint ? 'diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.42, 0.40, 0.38), max(worn, line) * 0.55); metalnessFactor = mix(metalnessFactor, 1.0, max(worn, line) * 0.8);' : ''}
  roughnessFactor = clamp(roughnessFactor + (stain - 0.5) * 0.55 - 0.10 * worn, 0.08, 1.0);`

/** Something clear: behind its surface one sees the room, bent and in the colour of the thing. `tint` is how little is left of
 * the colours of the room, and `milky` how much white stands in it. The renderer could do this exactly (`transmission`), but it
 * would draw the whole room once more for that. */
const clear = (bend: string, tint: string, milky: string) => `
  #if defined(USE_ENVMAP)
    vec3 into = refract(-geometryViewDir, geometryNormal, ${bend});
    vec3 deeper = vRest + (into * vTurn) * 0.07;
    float veil = smoothstep(0.15, 0.95, texture2D(stains, deeper.xy * 1.7 + deeper.zz).r * 0.65 + texture2D(stains, deeper.zy * 3.9 + deeper.xx).g * 0.35) * ${milky};
    vec3 through = textureLod(envMap, envMapRotation * transformDirectionByInverseViewMatrix(into, viewMatrix), 1.5).rgb;
    through = mix(through, vec3(dot(through, vec3(0.3, 0.55, 0.15))), ${tint});
    vec3 clearly = (through * 1.1 + 0.05) * diffuseColor.rgb;
    float much = (1.0 - veil) * 0.86;
    reflectedLight.directDiffuse *= 1.0 - much;
    reflectedLight.indirectDiffuse = mix(reflectedLight.indirectDiffuse, clearly, much);
  #endif`

const SKINS: Record<string, Skin> = {
  skin: { rough: 0.42, metal: 0.45, mirrors: 1.3, stained: true, colour: worn(true) },
  steel: { rough: 0.3, metal: 1, mirrors: 1.6, dark: true, stained: true, colour: worn(false) },
  rubber: { rough: 0.82, mirrors: 0.8, dark: true, stained: true, colour: worn(false) },
  glass: { rough: 0.07, mirrors: 2.2, dark: true },
  // Wet skin: its folds shine softly, and the drops on it like glass.
  wet: {
    rough: 0.34, mirrors: 1.7, bumps: ['wet', 1.7, 0.75],
    colour: 'diffuseColor.rgb *= 0.80 + 0.45 * min(high, 0.6); roughnessFactor = mix(roughnessFactor, 0.07, smoothstep(0.62, 0.8, high));',
  },
  // Thin skin lets some light through.
  fin: {
    rough: 0.28, mirrors: 1.5, bumps: ['wet', 2.6, 0.4],
    light: 'reflectedLight.indirectDiffuse *= 1.7; reflectedLight.directDiffuse = reflectedLight.directDiffuse * 0.8 + diffuseColor.rgb * 0.10;',
  },
  water: { rough: 0.03, mirrors: 2.4, stained: true, light: clear('0.75', '0.45', '0.25') },
  rock: {
    rough: 0.9, mirrors: 0.7, bumps: ['rock', 1.25, 1.1],
    colour: 'diffuseColor.rgb *= mix(0.30, 1.12, smoothstep(0.02, 0.62, high));',
  },
  crystal: { rough: 0.1, mirrors: 2.0, stained: true, light: clear('0.66', '0.35', '0.5') },
  ice: { rough: 0.14, mirrors: 1.3, stained: true, light: clear('0.76', '0.85', '0.8') },
  // Short threads catch the light at the edge of a shape.
  velvet: {
    rough: 1, mirrors: 0.9, bumps: ['velvet', 2.4, 0.6],
    colour: 'diffuseColor.rgb *= 0.70 + 0.50 * high;',
    light: 'float rim = pow(1.0 - saturate(dot(geometryNormal, geometryViewDir)), 2.2); reflectedLight.directDiffuse *= 1.0 + 1.1 * rim; reflectedLight.indirectDiffuse *= 1.0 + 1.6 * rim;',
  },
  horn: { rough: 0.3, mirrors: 1.3, deep: true },
  // The skin of a person: even, with a warm light in it. `skin` above is painted steel.
  hide: {
    rough: 0.5, mirrors: 0.9, stained: true, deep: true,
    colour: 'diffuseColor.rgb *= 0.93 + 0.14 * around(stains, 2.3).r;',
    light: 'reflectedLight.directDiffuse += diffuseColor.rgb * vec3(0.035, 0.020, 0.014);',
  },
  // Strands that shine.
  hair: { rough: 0.48, mirrors: 1.5, bumps: ['velvet', 1.5, 1.0], colour: 'diffuseColor.rgb *= 0.55 + 0.85 * high; roughnessFactor += 0.25 * (1.0 - high);' },
  cloth: { rough: 0.95, mirrors: 0.8, bumps: ['velvet', 4.6, 0.55], colour: 'diffuseColor.rgb *= 0.78 + 0.38 * high;' },
  // The wing of a moth or a small dragon: dry, and thin enough for some light.
  wing: {
    rough: 0.62, mirrors: 1.0, bumps: ['velvet', 3.4, 0.25],
    light: 'reflectedLight.indirectDiffuse *= 1.5; reflectedLight.directDiffuse = reflectedLight.directDiffuse * 0.85 + diffuseColor.rgb * 0.08;',
  },
  // A small cloud, thin at its edge.
  mist: { rough: 1, mirrors: 1, thin: true, light: 'diffuseColor.a = 0.55 * pow(saturate(dot(geometryNormal, geometryViewDir)), 1.6);' },
} // prettier-ignore

/** Is there a recipe for this kind of surface? */
export const isSkin = (kind: string) => kind in SKINS

const AROUND = `
  uniform sampler2D stains, bumpy; varying vec3 vRest; varying vec3 vRestNormal; varying mat3 vTurn;
  vec3 sides(float sharp) {
    vec3 much = pow(abs(normalize(vRestNormal)), vec3(sharp));
    return much / (much.x + much.y + much.z);
  }
  vec3 around(sampler2D picture, float often) {
    vec3 much = sides(4.0);
    return texture2D(picture, vRest.zy * often).rgb * much.x + texture2D(picture, vRest.xz * often).rgb * much.y + texture2D(picture, vRest.xy * often).rgb * much.z;
  }`

/** Gives `high`, and `leans`: where the bump leans, in the space in which the model was made. */
const bumpy = (often: number) => `
  vec3 much_ = sides(7.0), spot = vRest * ${often.toFixed(2)};
  vec3 atX = texture2D(bumpy, spot.zy).rgb, atY = texture2D(bumpy, spot.xz + 0.37).rgb, atZ = texture2D(bumpy, spot.xy + 0.71).rgb;
  float high = dot(much_, vec3(atX.b, atY.b, atZ.b));
  vec3 leans = much_.x * vec3(0.0, atX.g - 0.5, atX.r - 0.5) + much_.y * vec3(atY.r - 0.5, 0.0, atY.g - 0.5) + much_.z * vec3(atZ.r - 0.5, atZ.g - 0.5, 0.0);`

/** What a character is made of whose finer model could not be read: smooth, like a painted toy. */
export const toy = () => new MeshStandardMaterial({ vertexColors: true, roughness: 0.62, envMapIntensity: 1.1 })

/** One surface of a finer model. Without its pictures (on Low) it is smooth, and only its colour and its shine are left. */
export function skinOf(kind: string, pictures: SkinPictures): MeshStandardMaterial {
  const skin = SKINS[kind]
  if (!skin) throw new Error(`there is no recipe for ${kind}`)
  const { rough, metal = 0, mirrors, bumps, light, stained, dark = false, deep = !!bumps, thin = false } = skin
  const material = new MeshStandardMaterial({ name: kind, vertexColors: true, roughness: rough, metalness: metal, envMapIntensity: mirrors, transparent: thin, depthWrite: !thin })
  Object.assign(material.userData, { dark, deep })
  const relief = bumps && pictures[bumps[0]]
  const noise = stained && pictures.stains
  if ((bumps && !relief) || (stained && !noise) || (!bumps && !light && !skin.colour)) return material
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, { stains: { value: noise ?? null }, bumpy: { value: relief ?? null } })
    const join = (part: 'vertexShader' | 'fragmentShader', at: string, more: string) => {
      if (!shader[part].includes(at)) throw new Error(`three.js has no ${at} any more`)
      shader[part] = shader[part].replace(at, `${at}\n${more}`)
    }
    join('vertexShader', '#include <common>', 'varying vec3 vRest; varying vec3 vRestNormal; varying mat3 vTurn;')
    join('vertexShader', '#include <begin_vertex>', `
      vRest = position; vRestNormal = normal;
      #ifdef USE_SKINNING
        vTurn = normalMatrix * mat3(skinMatrix);
      #else
        vTurn = normalMatrix;
      #endif`) // prettier-ignore
    join('fragmentShader', '#include <common>', AROUND)
    join('fragmentShader', '#include <metalnessmap_fragment>', (bumps ? bumpy(bumps[1]) : '') + (skin.colour ?? ''))
    if (bumps) join('fragmentShader', '#include <normal_fragment_maps>', `normal = normalize(normal + vTurn * leans * ${(2 * bumps[2]).toFixed(2)});`)
    if (light) join('fragmentShader', '#include <lights_fragment_end>', light)
  }
  // three.js uses one program for all materials that look the same to it. It does not see what was added here.
  material.customProgramCacheKey = () => `skin ${kind}`
  return material
}
