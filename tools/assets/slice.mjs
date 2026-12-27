// Cuts a sheet of emblems apart by shape rather than by grid line, because long animals reach into the next cell.
import sharp from 'sharp'

const SOLID = 150 // alpha below this is the soft glow the model paints around things

export async function slice(raw, { columns, rows, names }, write) {
  const { data, info } = await sharp(raw).ensureAlpha().raw().toBuffer({ resolveWithObject: true })
  const { width, height } = info
  const owner = new Int16Array(width * height).fill(-1)
  const seen = new Uint8Array(width * height)
  const solid = (p) => data[p * 4 + 3] >= SOLID

  for (let start = 0; start < seen.length; start++) {
    if (seen[start] || !solid(start)) continue
    const shape = [start]
    seen[start] = 1
    let sumX = 0
    let sumY = 0
    for (let i = 0; i < shape.length; i++) {
      const p = shape[i]
      const x = p % width
      const y = (p - x) / width
      sumX += x
      sumY += y
      const next = [x > 0 && p - 1, x < width - 1 && p + 1, y > 0 && p - width, y < height - 1 && p + width]
      for (const n of next) {
        if (n === false || seen[n] || !solid(n)) continue
        seen[n] = 1
        shape.push(n)
      }
    }
    if (shape.length < 40) continue // dust
    const column = Math.floor((sumX / shape.length / width) * columns)
    const row = Math.floor((sumY / shape.length / height) * rows)
    for (const p of shape) owner[p] = row * columns + column
  }

  for (const [cell, name] of names.entries()) {
    const box = { left: width, top: height, right: -1, bottom: -1 }
    for (let p = 0; p < owner.length; p++) {
      if (owner[p] !== cell) continue
      const x = p % width
      const y = (p - x) / width
      box.left = Math.min(box.left, x)
      box.right = Math.max(box.right, x)
      box.top = Math.min(box.top, y)
      box.bottom = Math.max(box.bottom, y)
    }
    if (box.right < 0) throw new Error(`Nothing found in the cell for "${name}"`)
    const w = box.right - box.left + 1
    const h = box.bottom - box.top + 1
    const out = Buffer.alloc(w * h * 4)
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const p = (y + box.top) * width + x + box.left
        if (owner[p] !== cell) continue
        data.copy(out, (y * w + x) * 4, p * 4, p * 4 + 3)
        out[(y * w + x) * 4 + 3] = Math.min(255, ((data[p * 4 + 3] - SOLID) * 255) / (245 - SOLID))
      }
    }
    await write(name, sharp(out, { raw: { width: w, height: h, channels: 4 } }))
  }
}
