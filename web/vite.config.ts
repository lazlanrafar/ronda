import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  // No data: URLs, so the hub's CSP can stay at 'self'.
  build: { assetsInlineLimit: 0 },
  server: { proxy: { '/api': process.env.HUB ?? 'http://127.0.0.1:8099' } },
})
