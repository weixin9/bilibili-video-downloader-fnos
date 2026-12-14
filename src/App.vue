<script setup lang="ts">
import AppContent from './AppContent.vue'
import {
  GlobalThemeOverrides,
  zhCN,
  dateZhCN,
  NConfigProvider,
  NDialogProvider,
  NModalProvider,
  NNotificationProvider,
  NMessageProvider,
} from 'naive-ui'

const themeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#0EA5E9',
    primaryColorHover: '#36BFF5',
    primaryColorPressed: '#027FC2',
    primaryColorSuppl: '#36BFF5',
    borderRadius: '4px',
    borderRadiusSmall: '3px',
    heightMedium: '32px',
  },
  Tabs: {
    tabGapSmallLine: '10px',
    tabPaddingSmallLine: '6px 8px',
    tabTextColorActiveSegment: '#00AEECFF',
    tabTextColorHoverSegment: '#00AEECFF',
    tabColorSegment: '#DFF6FDFF',
    colorSegment: '#FFFFFFFF',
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
</script>

<template>
  <n-config-provider :theme-overrides="themeOverrides" :locale="zhCN" :date-locale="dateZhCN">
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
html,
body {
  overscroll-behavior-y: contain;
  -webkit-tap-highlight-color: transparent;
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
