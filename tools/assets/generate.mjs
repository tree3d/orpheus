// Makes the app's pictures through the local image gateway and writes them, resized, to web/public/art.
//   node generate.mjs              everything that does not exist yet
//   node generate.mjs orpheus ...  just these, again
import { access, mkdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import sharp from 'sharp'
import { MODEL, assets } from './manifest.mjs'
import { slice } from './slice.mjs'

const GATEWAY = process.env.ORPHEUS_GATEWAY ?? 'http://127.0.0.1:3000'
const here = path.dirname(fileURLToPath(import.meta.url))
const RAW = path.join(here, 'raw')
const OUT = path.join(here, '../../web/public/art')
const PARALLEL = 4

const exists = (file) => access(file).then(() => true, () => false)

async function request(name, { prompt, size, quality, background }) {
  const res = await fetch(`${GATEWAY}/v1/images/generate`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ provider: 'openai', model: MODEL, prompt, size, quality, background }),
  })
  const body = await res.json()
  const image = body.images?.[0]
  if (!image?.base64) throw new Error(`${name}: ${JSON.stringify(body.error ?? body).slice(0, 400)}`)
  return Buffer.from(image.base64, 'base64')
}

const clear = { r: 0, g: 0, b: 0, alpha: 0 }

const writeIcon = (name, emblem) =>
  emblem
    .resize(192, 192, { fit: 'contain', background: clear })
    .webp({ quality: 90 })
    .toFile(path.join(OUT, `icon-${name}.webp`))

async function make(name, force) {
  const asset = assets[name]
  if (!asset) throw new Error(`No asset called "${name}"`)
  const rawFile = path.join(RAW, `${name}.png`)
  if (force || !(await exists(rawFile))) await writeFile(rawFile, await request(name, asset))
  const raw = await readFile(rawFile)
  if (asset.grid) await slice(raw, asset.grid, writeIcon)
  else await sharp(raw).resize({ width: asset.width }).webp({ quality: 84 }).toFile(path.join(OUT, `${name}.webp`))
  console.log(`made ${name}`)
}

await mkdir(RAW, { recursive: true })
await mkdir(OUT, { recursive: true })
const asked = process.argv.slice(2)
const queue = asked.length ? asked : Object.keys(assets)
let failed = 0
await Promise.all(
  Array.from({ length: PARALLEL }, async () => {
    for (let name; (name = queue.shift()); ) {
      await make(name, asked.length > 0).catch((e) => {
        failed++
        console.error(String(e))
      })
    }
  }),
)
process.exitCode = failed ? 1 : 0
