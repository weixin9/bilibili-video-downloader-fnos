import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import UnoCSS from 'unocss/vite'
import vueJsx from '@vitejs/plugin-vue-jsx'
import vueDevTools from 'vite-plugin-vue-devtools'
import pkg from './package.json'

// https://vitejs.dev/config/
export default defineConfig(() => ({
  base: './',
  define: {
    'import.meta.env.VITE_APP_VERSION': JSON.stringify(pkg.version),
  },
  plugins: [vue(), UnoCSS(), vueJsx({}), vueDevTools()],
  clearScreen: false,
  server: {
    port: 5005,
    strictPort: true,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8080',
        changeOrigin: true,
        ws: true,
      },
    },
    watch: {
      ignored: ['**/src-server/**', '**/src-plugin/**', '**/fnos/**'],
    },
  },
}))
