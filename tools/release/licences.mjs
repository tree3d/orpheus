// Gathers the licences of everything that ends up in the download: node licences.mjs <file to write>
import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const project = join(dirname(fileURLToPath(import.meta.url)), '..', '..')
/** Licence files in a folder, including those kept in a folder of their own. */
const licencesIn = (folder, all = false) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((f) => all || isLicence(f.name))
    .flatMap((f) => (f.isDirectory() ? licencesIn(join(folder, f.name), true) : [join(folder, f.name)]))
const isLicence = (name) => /^(licen[cs]e|copying|notice|unlicense)/i.test(name)

/** Everything used by `name`, by way of the packages it needs to run. */
function npmPackages(name, from, found = new Map()) {
  let at = from
  while (!existsSync(join(at, 'node_modules', name, 'package.json'))) {
    if (dirname(at) === at) return found
    at = dirname(at)
  }
  const folder = join(at, 'node_modules', name)
  if (found.has(folder)) return found
  const about = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'))
  found.set(folder, { name: about.name, version: about.version, licence: about.license ?? 'see below', folder })
  for (const needed of Object.keys(about.dependencies ?? {})) npmPackages(needed, folder, found)
  return found
}

function crates() {
  const about = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--manifest-path', join(project, 'server/Cargo.toml')], { maxBuffer: 1 << 28 }),
  )
  return about.packages.filter((p) => p.source).map((p) => ({ name: p.name, version: p.version, licence: p.license, folder: dirname(p.manifest_path) }))
}

// The pages contain Vue, its router, Nuxt's client code, the score drawing and the typefaces.
const web = join(project, 'web')
const pages = new Map(['vue', 'vue-router', 'vexflow', '@fontsource-variable/handjet', '@fontsource/alegreya-sans', 'nuxt'].flatMap((n) => {
  const found = npmPackages(n, web)
  // Nuxt also brings its whole workshop of build tools. Of those only itself and a few small helpers reach the pages.
  const small = ['nuxt', 'ofetch', 'ufo', 'defu', 'hookable', 'unctx', 'destr', 'h3', 'klona', 'cookie-es', 'devalue', 'unhead', '@unhead/vue', 'perfect-debounce', 'radix3', 'rou3']
  return [...found].filter(([, p]) => n !== 'nuxt' || small.includes(p.name))
}))

const texts = new Map()
for (const part of [...crates(), ...pages.values()]) {
  const files = licencesIn(part.folder)
  const text = files.map((f) => readFileSync(f, 'utf8').replace(/\r\n/g, '\n').trim()).join('\n\n') || `(No licence file. Declared licence: ${part.licence})`
  texts.set(text, [...(texts.get(text) ?? []), `${part.name} ${part.version} (${part.licence})`])
}
const line = '='.repeat(80)
const sections = [...texts].map(([text, names]) => `${line}\n${[...new Set(names)].sort().join('\n')}\n${line}\n\n${text}\n`)
writeFileSync(process.argv[2], `Orpheus contains the work of others, under these licences.\n\n${sections.join('\n')}`.replace(/\n/g, '\r\n'))
console.log(`${[...texts.values()].flat().length} packages, ${texts.size} different licence texts`)
