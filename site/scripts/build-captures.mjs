import { mkdir, readdir, stat } from 'node:fs/promises'
import { createReadStream, createWriteStream } from 'node:fs'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import sharp from 'sharp'

// Turns the Playwright baseline PNGs (frontend/e2e/visual) into the optimised
// WebP set published by the site: 9 screens, cropped to a viewport window,
// quality 80. Outputs land in site/public/screenshots and are committed, so
// the Pages build never re-derives them.

const REPO = path.resolve(fileURLToPath(import.meta.url), '../../..')
const SRC = path.join(REPO, 'frontend/e2e/visual')
const OUT = path.join(REPO, 'site/public/screenshots')

const WIDTHS = {
  1440: { crop: 900 },
  375: { crop: 812 }
}

const SCREENS = [
  'dashboard',
  'registry',
  'residents',
  'meetings',
  'budget',
  'contracts',
  'documents',
  'logbook',
  'tasks'
]

const THEMES = ['light', 'dark']

async function totalSize(dir) {
  let total = 0
  for (const name of await readdir(dir)) {
    total += (await stat(path.join(dir, name))).size
  }
  return total
}

await mkdir(OUT, { recursive: true })

const jobs = []
for (const screen of SCREENS) {
  for (const [width, { crop }] of Object.entries(WIDTHS)) {
    for (const theme of THEMES) {
      const src = path.join(SRC, `${screen}--${width}--${theme}.png`)
      const dst = path.join(OUT, `${screen}--${width}--${theme}.webp`)
      jobs.push(
        new Promise((resolve, reject) => {
          createReadStream(src)
            .pipe(
              sharp()
                .extract({ left: 0, top: 0, width: Number(width), height: crop })
                .webp({ quality: 80 })
            )
            .pipe(createWriteStream(dst))
            .on('finish', resolve)
            .on('error', reject)
        })
      )
    }
  }
}

await Promise.all(jobs)

const files = await readdir(OUT)
console.log(`${files.length} captures written to ${path.relative(REPO, OUT)}`)
console.log(`total: ${((await totalSize(OUT)) / 1024 / 1024).toFixed(2)} MB`)
