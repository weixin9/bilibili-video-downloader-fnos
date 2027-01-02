import { computed, ref, watchEffect } from 'vue'
import { getTrimApp, waitForTrimHost } from './useFnosPicker.ts'

export type ThemeMode = 'auto' | 'light' | 'dark'

const THEME_STORAGE_KEY = 'bvd_theme_mode'

function readStoredThemeMode(): ThemeMode {
  if (typeof window === 'undefined') {
    return 'auto'
  }
  const raw = localStorage.getItem(THEME_STORAGE_KEY)
  if (raw === 'light' || raw === 'dark' || raw === 'auto') {
    return raw
  }
  return 'auto'
}

function normalizeThemeValue(val: unknown): 'light' | 'dark' | null {
  if (val === 'dark' || val === 'night') {
    return 'dark'
  }
  if (val === 'light' || val === 'day') {
    return 'light'
  }
  if (typeof val === 'boolean') {
    return val ? 'dark' : 'light'
  }
  if (val && typeof val === 'object') {
    const record = val as Record<string, unknown>
    return normalizeThemeValue(record.theme ?? record.nightMode ?? record.mode)
  }
  return null
}

const themeMode = ref<ThemeMode>(readStoredThemeMode())
const systemDark = ref<boolean>(
  typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    ? window.matchMedia('(prefers-color-scheme: dark)').matches
    : false,
)
const fnosTheme = ref<'light' | 'dark' | null>(null)

const isDark = computed<boolean>(() => {
  if (themeMode.value === 'dark') {
    return true
  }
  if (themeMode.value === 'light') {
    return false
  }
  if (fnosTheme.value !== null) {
    return fnosTheme.value === 'dark'
  }
  return systemDark.value
})

let initialized = false

function applyDomTheme(dark: boolean) {
  if (typeof document === 'undefined') {
    return
  }
  document.documentElement.classList.toggle('dark', dark)
  document.documentElement.style.colorScheme = dark ? 'dark' : 'light'
}

async function syncFnosHostTheme() {
  const app = getTrimApp()
  const available = await waitForTrimHost(app)
  if (!available) {
    return
  }

  // 1. 先尝试从握手缓存的 osConnector.config.os.theme 读取
  const internal = app as unknown as {
    osConnector?: {
      config?: {
        os?: {
          theme?: unknown
        }
      }
    } | null
  }
  const initialOsTheme = normalizeThemeValue(internal.osConnector?.config?.os?.theme)
  if (initialOsTheme) {
    fnosTheme.value = initialOsTheme
  }

  // 2. 通过官方 getPlatformConfig 获取最新宿主主题
  const refreshFromPlatformConfig = async () => {
    try {
      const cfg = await app.getPlatformConfig()
      const resolved = normalizeThemeValue(cfg?.theme)
      if (resolved) {
        fnosTheme.value = resolved
      }
    } catch {
      // 部分宿主未授权或不支持 getPlatformConfig 时静默回退系统 prefers-color-scheme
    }
  }
  await refreshFromPlatformConfig()

  // 3. 监听飞牛 Web 宿主主题变更事件与页面重新激活事件
  if (app.isWeb) {
    const handleThemeEvent = (payload: unknown) => {
      const resolved = normalizeThemeValue(payload)
      if (resolved) {
        fnosTheme.value = resolved
      } else {
        void refreshFromPlatformConfig()
      }
    }
    for (const eventName of ['themeChange', 'os/theme', 'theme']) {
      app.$on(eventName, handleThemeEvent).catch(() => {})
    }
  }

  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') {
        void refreshFromPlatformConfig()
      }
    })
  }
}

function ensureThemeInitialized() {
  if (initialized || typeof window === 'undefined') {
    return
  }
  initialized = true

  applyDomTheme(isDark.value)

  watchEffect(() => {
    applyDomTheme(isDark.value)
  })

  if (typeof window.matchMedia === 'function') {
    const mql = window.matchMedia('(prefers-color-scheme: dark)')
    systemDark.value = mql.matches
    mql.addEventListener('change', (e) => {
      systemDark.value = e.matches
    })
  }

  void syncFnosHostTheme()
}

export function setThemeMode(mode: ThemeMode) {
  themeMode.value = mode
  if (typeof window !== 'undefined') {
    localStorage.setItem(THEME_STORAGE_KEY, mode)
  }
}

export function useTheme() {
  ensureThemeInitialized()
  return {
    themeMode,
    isDark,
    setThemeMode,
  }
}
