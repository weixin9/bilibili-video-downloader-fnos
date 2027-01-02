<script setup lang="ts">
import { computed, onMounted } from 'vue'
import AppContent from './AppContent.vue'
import { commands } from './bindings.ts'
import {
  darkTheme,
  GlobalThemeOverrides,
  zhCN,
  dateZhCN,
  NConfigProvider,
  NDialogProvider,
  NGlobalStyle,
  NModalProvider,
  NNotificationProvider,
  NMessageProvider,
} from 'naive-ui'
import { useTheme } from './composables/useTheme.ts'

const { isDark } = useTheme()

const CACHE_BUST_VER_KEY = 'bvd_cache_bust_ver'

onMounted(async () => {
  try {
    const info = await commands.getServerInfo()
    const serverVer = info.version?.trim()
    if (!serverVer) {
      return
    }
    if (serverVer === import.meta.env.VITE_APP_VERSION) {
      sessionStorage.removeItem(CACHE_BUST_VER_KEY)
      const currentUrl = new URL(window.location.href)
      if (currentUrl.searchParams.has('_v') || currentUrl.searchParams.has('_t')) {
        currentUrl.searchParams.delete('_v')
        currentUrl.searchParams.delete('_t')
        window.history.replaceState(null, '', currentUrl.toString())
      }
      return
    }
    // 若飞牛 Web 桌面 iframe 窗口仍命中了旧版缓存的 index.html，主动绕过缓存拉取新入口并刷新
    if (sessionStorage.getItem(CACHE_BUST_VER_KEY) === serverVer) {
      return
    }
    sessionStorage.setItem(CACHE_BUST_VER_KEY, serverVer)
    await fetch(window.location.pathname, { cache: 'reload', credentials: 'same-origin' }).catch(() => {})
    const nextUrl = new URL(window.location.href)
    nextUrl.searchParams.set('_v', serverVer)
    window.location.replace(nextUrl.toString())
  } catch {
    // ignore transient startup network error
  }
})

const baseThemeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#0EA5E9',
    primaryColorHover: '#36BFF5',
    primaryColorPressed: '#027FC2',
    primaryColorSuppl: '#36BFF5',
    borderRadius: '4px',
    borderRadiusSmall: '3px',
    heightMedium: '32px',
  },
  Button: {
    paddingSmall: '0 8px',
    paddingMedium: '0 12px',
  },
  Radio: {
    buttonColorActive: '#0EA5E9',
    buttonTextColorActive: '#FFF',
  },
  Dropdown: {
    borderRadius: '5px',
    padding: '6px 2px',
    optionColorHover: '#0EA5E9',
    optionTextColorHover: '#FFF',
    optionHeightMedium: '28px',
  },
}

const lightThemeOverrides: GlobalThemeOverrides = {
  ...baseThemeOverrides,
  Input: {
    color: '#FFFFFF',
    colorFocus: '#FFFFFF',
  },
  Tabs: {
    tabGapSmallLine: '10px',
    tabPaddingSmallLine: '6px 8px',
    tabTextColorActiveSegment: '#00AEECFF',
    tabTextColorHoverSegment: '#00AEECFF',
    tabColorSegment: '#DFF6FDFF',
    colorSegment: '#FFFFFFFF',
  },
}

const darkThemeOverrides: GlobalThemeOverrides = {
  ...baseThemeOverrides,
  common: {
    ...baseThemeOverrides.common,
    bodyColor: '#101014',
    cardColor: '#18181C',
    modalColor: '#222228',
    popoverColor: '#2A2A32',
  },
  Input: {
    color: '#222228',
    colorFocus: '#222228',
  },
  Tabs: {
    tabGapSmallLine: '10px',
    tabPaddingSmallLine: '6px 8px',
    tabTextColorActiveSegment: '#38BDF8',
    tabTextColorHoverSegment: '#38BDF8',
    tabColorSegment: 'rgba(14, 165, 233, 0.22)',
    colorSegment: '#1A1A20',
  },
}

const activeThemeOverrides = computed<GlobalThemeOverrides>(() =>
  isDark.value ? darkThemeOverrides : lightThemeOverrides,
)
</script>

<template>
  <n-config-provider
    :theme="isDark ? darkTheme : null"
    :theme-overrides="activeThemeOverrides"
    :locale="zhCN"
    :date-locale="dateZhCN">
    <n-global-style />
    <n-dialog-provider>
      <n-modal-provider>
        <n-notification-provider placement="bottom-right" :max="3">
          <n-message-provider>
            <AppContent />
          </n-message-provider>
        </n-notification-provider>
      </n-modal-provider>
    </n-dialog-provider>
  </n-config-provider>
</template>

<style>
:root {
  --bvd-selected-bg: rgb(204, 232, 255);
  --bvd-selected-border: rgba(14, 165, 233, 0.35);
}

html.dark {
  --bvd-selected-bg: rgba(14, 165, 233, 0.24);
  --bvd-selected-border: rgba(56, 189, 248, 0.5);
}

html,
body {
  overscroll-behavior-y: contain;
  -webkit-tap-highlight-color: transparent;
  background-color: #ffffff;
  color: #1f2328;
}

html.dark,
html.dark body {
  background-color: #101014;
  color: rgba(255, 255, 255, 0.88);
}

@media (hover: none) and (pointer: coarse) {
  .pc-selection-hint {
    display: none;
  }
}

@media (max-width: 767.9px) {
  .pc-selection-hint {
    display: none;
  }

  /* 对话框在窄屏下不超出屏幕 */
  .n-dialog.n-modal,
  .n-card.n-modal {
    width: calc(100vw - 16px) !important;
    max-width: calc(100vw - 16px) !important;
    max-height: calc(100dvh - 24px);
    overflow-y: auto;
  }

  /* 避免 iOS Safari 聚焦输入框时自动缩放页面 */
  .n-input .n-input__input-el,
  .n-input .n-input__textarea-el {
    font-size: 16px;
  }

  /* 提示/通知不被底部菜单遮挡 */
  .n-notification-container.n-notification-container--placement-bottom-right {
    right: 8px;
    bottom: 64px;
  }
}
</style>
