<script setup lang="tsx">
import { ref, provide, useTemplateRef, computed, watch } from 'vue'
import { useStore } from './store.ts'
import LogDialog from './dialogs/LogDialog.vue'
import {
  PhClockCounterClockwise,
  PhInfo,
  PhGearSix,
  PhMagnifyingGlass,
  PhStar,
  PhClock,
  PhHeart,
  PhDownload,
  PhPlayCircle,
  PhFilmStrip,
  PhUser,
  PhCaretRight,
} from '@phosphor-icons/vue'
import AboutDialog from './dialogs/AboutDialog.vue'
import TelemetryPromptDialog from './dialogs/TelemetryPromptDialog.vue'
import TitleBar from './components/TitleBar.vue'
import SettingsDialog from './dialogs/SettingsDialog/SettingsDialog.vue'
import SearchPane from './panes/SearchPane/SearchPane.vue'
import FavPane from './panes/FavPane/FavPane.vue'
import WatchLaterPane from './panes/WatchLaterPane/WatchLaterPane.vue'
import DownloadPane from './panes/DownloadPane/DownloadPane.vue'
import LibraryPane from './panes/LibraryPane/LibraryPane.vue'
import { searchPaneRefKey, navDownloadButtonRefKey } from './injection_keys.ts'
import BangumiFollowPane from './panes/BangumiFollow/BangumiFollowPane.vue'
import HistoryPane from './panes/HistoryPane/HistoryPane.vue'
import { NBadge, NButton, NDrawer, NDrawerContent, NIcon, NTooltip } from 'naive-ui'
import { useIsMobile } from './composables/useIsMobile.ts'

export type CurrentNavName = 'search' | 'fav' | 'history' | 'bangumi_follow' | 'watch_later' | 'download' | 'library'

const store = useStore()
const isMobile = useIsMobile()

// 手机端「我的」板块内通过顶部标签切换的子页面
const mineTabs: { name: CurrentNavName; label: string }[] = [
  { name: 'fav', label: '收藏夹' },
  { name: 'history', label: '历史记录' },
  { name: 'bangumi_follow', label: '追番追剧' },
  { name: 'watch_later', label: '稍后再看' },
]
const lastMineNav = ref<CurrentNavName>('fav')
const isMineActive = computed<boolean>(() => mineTabs.some(({ name }) => name === store.currentNavName))

watch(
  () => store.currentNavName,
  (nav) => {
    if (mineTabs.some(({ name }) => name === nav)) {
      lastMineNav.value = nav
    }
  },
)

const settingsSheetShowing = ref<boolean>(false)
const settingsSheetItems = [
  { key: 'settings', label: '配置', icon: PhGearSix },
  { key: 'log', label: '日志', icon: PhClockCounterClockwise },
  { key: 'about', label: '关于', icon: PhInfo },
] as const

function handleSettingsSheetClick(key: (typeof settingsSheetItems)[number]['key']) {
  settingsSheetShowing.value = false
  if (key === 'settings') {
    settingsDialogShowing.value = true
  } else if (key === 'log') {
    logDialogShowing.value = true
  } else {
    aboutDialogShowing.value = true
  }
}

const logDialogShowing = ref<boolean>(false)
const aboutDialogShowing = ref<boolean>(false)
const settingsDialogShowing = ref<boolean>(false)

const searchPaneRef = useTemplateRef('searchPaneRef')
const downloadButtonRef = useTemplateRef('downloadButtonRef')

provide(searchPaneRefKey, searchPaneRef)
provide(navDownloadButtonRefKey, downloadButtonRef)
</script>

<template>
  <div class="app-root flex flex-col bg-white dark:bg-[#101014] text-gray-900 dark:text-gray-100">
    <TitleBar />

    <div
      v-if="store.config !== undefined"
      class="flex-1 min-h-0 w-full flex max-md:flex-col overflow-hidden select-none">
      <div
        v-if="!isMobile"
        class="flex flex-col px-1 box-border border-r-solid border-r-1 border-r-[#DADADA] dark:border-r-[#2D2D33] bg-[#F9F9F9] dark:bg-[#18181C] flex-shrink-0 overflow-y-auto">
        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          搜索
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'search'"
              :class="{ 'text-sky-5': store.currentNavName === 'search' }">
              <PhMagnifyingGlass :weight="store.currentNavName === 'search' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          收藏夹
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'fav'"
              :class="{ 'text-sky-5': store.currentNavName === 'fav' }">
              <PhStar :weight="store.currentNavName === 'fav' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          历史记录
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'history'"
              :class="{ 'text-sky-5': store.currentNavName === 'history' }">
              <PhClock :weight="store.currentNavName === 'history' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          追番追剧
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'bangumi_follow'"
              :class="{ 'text-sky-5': store.currentNavName === 'bangumi_follow' }">
              <PhHeart :weight="store.currentNavName === 'bangumi_follow' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          稍后再看
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'watch_later'"
              :class="{ 'text-sky-5': store.currentNavName === 'watch_later' }">
              <PhPlayCircle :weight="store.currentNavName === 'watch_later' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          下载任务
          <template #trigger>
            <n-badge :value="store.uncompletedProgressesCount" :offset="[-7, 7]">
              <div
                ref="downloadButtonRef"
                class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
                @click="store.currentNavName = 'download'"
                :class="{ 'text-sky-5': store.currentNavName === 'download' }">
                <PhDownload :weight="store.currentNavName === 'download' ? 'fill' : 'regular'" size="28" />
              </div>
            </n-badge>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          已下载内容
          <template #trigger>
            <div
              class="flex cursor-pointer hover:text-sky-5 dark:hover:text-sky-4 hover:bg-gray-2/70 dark:hover:bg-white/10 rounded p-1 my-1"
              @click="store.currentNavName = 'library'"
              :class="{ 'text-sky-5': store.currentNavName === 'library' }">
              <PhFilmStrip :weight="store.currentNavName === 'library' ? 'fill' : 'regular'" size="28" />
            </div>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          配置
          <template #trigger>
            <n-button text class="mt-auto p-1" @click="settingsDialogShowing = true">
              <n-icon size="28">
                <PhGearSix />
              </n-icon>
            </n-button>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          日志
          <template #trigger>
            <n-button text class="p-1" @click="logDialogShowing = true">
              <n-icon size="28">
                <PhClockCounterClockwise />
              </n-icon>
            </n-button>
          </template>
        </n-tooltip>

        <n-tooltip placement="right" trigger="hover" :show-arrow="false">
          关于
          <template #trigger>
            <n-button text class="p-1 mb-1" @click="aboutDialogShowing = true">
              <n-icon size="28">
                <PhInfo />
              </n-icon>
            </n-button>
          </template>
        </n-tooltip>
      </div>
      <div class="flex flex-col flex-1 min-w-0 min-h-0">
        <div
          v-if="isMobile && isMineActive"
          class="flex shrink-0 bg-white dark:bg-[#18181C] border-b-solid border-b-1 border-b-[#E5E5E5] dark:border-b-[#2D2D33]">
          <div
            v-for="tab in mineTabs"
            :key="tab.name"
            class="flex-1 text-center py-2.5 text-sm cursor-pointer border-b-solid border-b-2 whitespace-nowrap"
            :class="
              store.currentNavName === tab.name
                ? 'text-sky-5 dark:text-sky-4 font-medium border-b-sky-5'
                : 'text-gray-6 dark:text-gray-4 border-b-transparent'
            "
            @click="store.currentNavName = tab.name">
            {{ tab.label }}
          </div>
        </div>

        <div class="relative flex-1 min-h-0 w-full overflow-hidden">
          <transition name="fade">
            <SearchPane class="absolute inset-0" v-show="store.currentNavName === 'search'" ref="searchPaneRef" />
          </transition>
          <transition name="fade">
            <FavPane class="absolute inset-0" v-show="store.currentNavName === 'fav'" />
          </transition>
          <transition name="fade">
            <HistoryPane class="absolute inset-0" v-show="store.currentNavName === 'history'" />
          </transition>
          <transition name="fade">
            <BangumiFollowPane class="absolute inset-0" v-show="store.currentNavName === 'bangumi_follow'" />
          </transition>
          <transition name="fade">
            <WatchLaterPane class="absolute inset-0" v-show="store.currentNavName === 'watch_later'" />
          </transition>
          <transition name="fade">
            <DownloadPane class="absolute inset-0" v-show="store.currentNavName === 'download'" />
          </transition>
          <transition name="fade">
            <LibraryPane class="absolute inset-0" v-show="store.currentNavName === 'library'" />
          </transition>
        </div>
      </div>

      <!-- 手机端底部菜单栏 -->
      <nav
        v-if="isMobile"
        class="mobile-nav flex shrink-0 bg-[#F9F9F9] dark:bg-[#18181C] border-t-solid border-t-1 border-t-[#DADADA] dark:border-t-[#2D2D33]">
        <div
          class="mobile-nav-item"
          :class="{ 'text-sky-5': store.currentNavName === 'search' }"
          @click="store.currentNavName = 'search'">
          <PhMagnifyingGlass :weight="store.currentNavName === 'search' ? 'fill' : 'regular'" size="24" />
          <span>搜索</span>
        </div>

        <div
          class="mobile-nav-item"
          :class="{ 'text-sky-5': isMineActive }"
          @click="store.currentNavName = isMineActive ? store.currentNavName : lastMineNav">
          <PhUser :weight="isMineActive ? 'fill' : 'regular'" size="24" />
          <span>我的</span>
        </div>

        <div
          class="mobile-nav-item"
          :class="{ 'text-sky-5': store.currentNavName === 'download' }"
          @click="store.currentNavName = 'download'">
          <n-badge :value="store.uncompletedProgressesCount" :offset="[4, -2]">
            <div ref="downloadButtonRef" class="flex">
              <PhDownload :weight="store.currentNavName === 'download' ? 'fill' : 'regular'" size="24" />
            </div>
          </n-badge>
          <span>任务</span>
        </div>

        <div
          class="mobile-nav-item"
          :class="{ 'text-sky-5': store.currentNavName === 'library' }"
          @click="store.currentNavName = 'library'">
          <PhFilmStrip :weight="store.currentNavName === 'library' ? 'fill' : 'regular'" size="24" />
          <span>内容</span>
        </div>

        <div
          class="mobile-nav-item"
          :class="{ 'text-sky-5': settingsSheetShowing }"
          @click="settingsSheetShowing = true">
          <PhGearSix :weight="settingsSheetShowing ? 'fill' : 'regular'" size="24" />
          <span>设置</span>
        </div>
      </nav>
    </div>

    <!-- 手机端「设置」二级菜单 -->
    <n-drawer v-model:show="settingsSheetShowing" placement="bottom" :height="232" :trap-focus="false">
      <n-drawer-content title="设置" :native-scrollbar="false" closable>
        <div class="flex flex-col">
          <div
            v-for="item in settingsSheetItems"
            :key="item.key"
            class="flex items-center gap-3 py-3 px-1 cursor-pointer active:bg-gray-1 dark:active:bg-white/10 border-b-solid border-b-1 border-b-[#F0F0F0] dark:border-b-[#2D2D33] last:border-b-0"
            @click="handleSettingsSheetClick(item.key)">
            <n-icon size="22">
              <component :is="item.icon" />
            </n-icon>
            <span class="flex-1 text-base">{{ item.label }}</span>
            <n-icon size="18" class="text-gray-4">
              <PhCaretRight />
            </n-icon>
          </div>
        </div>
      </n-drawer-content>
    </n-drawer>

    <SettingsDialog v-model:showing="settingsDialogShowing" />
    <LogDialog v-model:showing="logDialogShowing" />
    <AboutDialog v-model:showing="aboutDialogShowing" />
    <TelemetryPromptDialog />
  </div>
</template>

<style scoped>
.app-root {
  height: 100vh;
  height: 100dvh;
}

.mobile-nav {
  padding-bottom: env(safe-area-inset-bottom);
}

.mobile-nav-item {
  @apply flex flex-1 flex-col items-center justify-center gap-0.5 py-1.5 text-11px text-gray-6 cursor-pointer;
  min-height: 50px;
  -webkit-tap-highlight-color: transparent;
}

:global(html.dark) .mobile-nav-item {
  color: #9ca3af;
}

:global(html.dark) .mobile-nav-item.text-sky-5 {
  color: #38bdf8;
}

.mobile-nav-item:active {
  @apply bg-gray-2/70;
}

:global(html.dark) .mobile-nav-item:active {
  background-color: rgba(255, 255, 255, 0.08);
}

:global(.n-notification-main__header) {
  @apply break-words;
}

:global(.n-tabs-pane-wrapper) {
  @apply h-full;
}

:global(.selection-area) {
  @apply bg-[rgba(46,115,252,0.5)];
}

:deep(.n-badge-sup) {
  @apply pointer-events-none;
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.2s ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
