<script setup lang="tsx">
import icon from '../assets/app-icon.png'
import { computed, ref } from 'vue'
import { PhDesktop, PhMoon, PhSun } from '@phosphor-icons/vue'
import { DropdownOption, NButton, NDropdown, NIcon, NTag } from 'naive-ui'
import { useStore } from '../store.ts'
import { ensureHttps } from '../utils.tsx'
import LoginDialog from '../dialogs/LoginDialog.vue'
import { ThemeMode, useTheme } from '../composables/useTheme.ts'

const store = useStore()
const { themeMode, isDark, setThemeMode } = useTheme()

const loginDialogShowing = ref<boolean>(false)

const themeOptions: DropdownOption[] = [
  {
    label: '跟随系统 / 飞牛主题',
    key: 'auto',
    icon: () => (
      <NIcon size="16">
        <PhDesktop />
      </NIcon>
    ),
  },
  {
    label: '浅色模式',
    key: 'light',
    icon: () => (
      <NIcon size="16">
        <PhSun />
      </NIcon>
    ),
  },
  {
    label: '深色模式',
    key: 'dark',
    icon: () => (
      <NIcon size="16">
        <PhMoon />
      </NIcon>
    ),
  },
]

const themeTooltip = computed<string>(() => {
  if (themeMode.value === 'light') return '当前：浅色模式（点击切换）'
  if (themeMode.value === 'dark') return '当前：深色模式（点击切换）'
  return `当前：跟随系统（${isDark.value ? '深色' : '浅色'}）`
})

function handleThemeSelect(key: string) {
  if (key === 'auto' || key === 'light' || key === 'dark') {
    setThemeMode(key as ThemeMode)
  }
}
</script>

<template>
  <div
    class="flex items-center bg-[#F2F2F2] dark:bg-[#18181C] border-b-solid border-b-1 border-b-[#DADADA] dark:border-b-[#2D2D33] h-10 px-2 flex-shrink-0">
    <img :src="icon" alt="icon" class="mr-2 w-6 h-6 shrink-0" draggable="false" />
    <span class="text-base font-medium select-none truncate min-w-0">Bi视频下载器</span>
    <n-tag class="ml-2 max-md:hidden" size="small" type="info" :bordered="false">WebUI</n-tag>

    <div class="flex items-center gap-2 ml-auto mr-2 shrink-0 max-md:mr-0 max-md:pl-2">
      <n-dropdown trigger="click" :options="themeOptions" :value="themeMode" @select="handleThemeSelect">
        <n-button quaternary circle size="small" :title="themeTooltip">
          <template #icon>
            <n-icon size="18">
              <PhDesktop v-if="themeMode === 'auto'" />
              <PhMoon v-else-if="themeMode === 'dark'" />
              <PhSun v-else />
            </n-icon>
          </template>
        </n-button>
      </n-dropdown>

      <div class="flex whitespace-nowrap" @click="loginDialogShowing = true">
        <div v-if="store.userInfo !== undefined" class="flex items-center gap-2 whitespace-nowrap cursor-pointer">
          <img
            class="w-8 h-8 rounded-full"
            :src="`${ensureHttps(store.userInfo.face)}@128w_128h`"
            alt=""
            draggable="false" />
          <div class="line-clamp-1 max-md:max-w-20">{{ store.userInfo.uname }}</div>
        </div>
        <div v-else class="flex items-center gap-2 whitespace-nowrap cursor-pointer">
          <img
            class="w-8 h-8 rounded-full"
            src="https://i0.hdslb.com/bfs/face/member/noface.jpg@128w_128h"
            alt=""
            draggable="false" />
          <div class="line-clamp-1 max-md:max-w-20">未登录</div>
        </div>
      </div>
    </div>

    <LoginDialog v-model:showing="loginDialogShowing" />
  </div>
</template>
