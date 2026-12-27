// Draws the two seamless tile floors behind the pages: pale stone and lapis. Run once: node floor.mjs
import { writeFile } from 'node:fs/promises'

const CELLS = 14
const SIZE = 22
const SPAN = CELLS * SIZE

let state = 11
const random = () => ((state = (state * 48271) % 2147483647) / 2147483647)

function floor(mortar, shades) {
  // Corners are shared and wrap round, so neighbouring tiles fit and the edges meet.
  const corner = Array.from({ length: CELLS * CELLS }, () => [random() * 5 - 2.5, random() * 5 - 2.5])
  const at = (x, y) => {
    const [dx, dy] = corner[(y % CELLS) * CELLS + (x % CELLS)]
    return [x * SIZE + dx, y * SIZE + dy]
  }
  const tiles = []
  for (let y = -1; y <= CELLS; y++) {
    for (let x = -1; x <= CELLS; x++) {
      const [cx, cy] = [(x + CELLS) % CELLS, (y + CELLS) % CELLS]
      const shift = ([px, py], ox, oy) => [px + (x - cx) * SIZE + ox, py + (y - cy) * SIZE + oy]
      const corners = [
        shift(at(cx, cy), 0.8, 0.8),
        shift(at((cx + 1) % CELLS, cy), cx + 1 === CELLS ? SPAN - 0.8 : -0.8, 0.8),
        shift(at((cx + 1) % CELLS, (cy + 1) % CELLS), cx + 1 === CELLS ? SPAN - 0.8 : -0.8, cy + 1 === CELLS ? SPAN - 0.8 : -0.8),
        shift(at(cx, (cy + 1) % CELLS), 0.8, cy + 1 === CELLS ? SPAN - 0.8 : -0.8),
      ]
      const shade = shades[(cx * 7 + cy * 13 + cx * cy * 5) % shades.length]
      tiles.push(`<path fill="${shade}" d="M${corners.map((c) => c.map((n) => n.toFixed(1)).join(' ')).join('L')}Z"/>`)
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${SPAN}" height="${SPAN}" viewBox="0 0 ${SPAN} ${SPAN}"><path fill="${mortar}" d="M0 0h${SPAN}v${SPAN}H0z"/>${tiles.join('')}</svg>`
}

const out = new URL('../../web/public/art/', import.meta.url)
await writeFile(new URL('floor-stone.svg', out), floor('#d9dedc', ['#e6eae8', '#e3e8e6', '#e8ebe9', '#e4e8e7', '#e1e6e5']))
await writeFile(new URL('floor-lapis.svg', out), floor('#111f56', ['#16296b', '#182c72', '#152665', '#192e76', '#17296e']))
