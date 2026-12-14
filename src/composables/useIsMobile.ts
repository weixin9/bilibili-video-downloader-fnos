import { readonly, ref } from 'vue'

// 与 UnoCSS 的 `max-md:` 断点保持一致：视口宽度 < 768px 视为手机布局
const MOBILE_MEDIA_QUERY = '(max-width: 767.9px)'

const isMobile = ref<boolean>(false)
let initialized = false

function init() {
  if (initialized || typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return
  }
  initialized = true
  const mql = window.matchMedia(MOBILE_MEDIA_QUERY)
  isMobile.value = mql.matches
  mql.addEventListener('change', (e) => {
    isMobile.value = e.matches
  })
}

export function useIsMobile() {
  init()
  return readonly(isMobile)
}

export function isMobileViewport(): boolean {
  init()
  return isMobile.value
}
