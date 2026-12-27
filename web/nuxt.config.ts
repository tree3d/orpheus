const server = process.env.ORPHEUS_SERVER ?? 'http://127.0.0.1:5758'

// The Rust server does all the work, so this is a plain client-side app. In development its API calls are
// passed on; once built, the Rust server hands out these pages itself.
export default defineNuxtConfig({
  compatibilityDate: '2026-12-01',
  ssr: false,
  telemetry: false,
  devtools: { enabled: false },
  devServer: { port: 5757 },
  nitro: { devProxy: { '/api': { target: `${server}/api`, changeOrigin: true } } },
  css: [
    '@fontsource-variable/handjet/full.css',
    '@fontsource/alegreya-sans/latin-400.css',
    '@fontsource/alegreya-sans/latin-500.css',
    '@fontsource/alegreya-sans/latin-700.css',
    '~/assets/main.css',
  ],
  app: {
    head: {
      title: 'Orpheus',
      htmlAttrs: { lang: 'en' },
      meta: [
        { name: 'description', content: 'Make instrumental tunes and learn to play them.' },
        { name: 'theme-color', content: '#16296b' },
      ],
      link: [{ rel: 'icon', type: 'image/webp', href: '/art/icon-melody.webp' }],
    },
  },
  typescript: { strict: true },
})
