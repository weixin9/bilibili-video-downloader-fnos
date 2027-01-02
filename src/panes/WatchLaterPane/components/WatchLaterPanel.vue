<script setup lang="ts">
import { commands, MediaInWatchLater, WatchLaterInfo, WatchLaterWatchStatus } from '../../../bindings.ts'
import { computed, inject, onMounted, ref, useTemplateRef, watch } from 'vue'
import { createSelectionOptions, useEpisodeDropdown, useEpisodeSelection } from '../../../utils.tsx'
import { SelectionArea } from '@viselect/vue'
import { useIsMobile } from '../../../composables/useIsMobile.ts'
import { searchPaneRefKey } from '../../../injection_keys.ts'
import { useStore } from '../../../store.ts'
import WatchLaterCard from './WatchLaterCard.vue'
import { NButton, NDialog, NDropdown, NModal, NPagination, NSelect, NSwitch, NTag, NTime, useMessage } from 'naive-ui'

const watchLaterInfo = defineModel<WatchLaterInfo>('watchLaterInfo', { required: true })

const store = useStore()
const message = useMessage()
const searchPaneRef = inject(searchPaneRefKey)

const watchStatus = ref<WatchLaterWatchStatus>()
const checking = ref(false)
const configModalShowing = ref(false)
const refreshing = ref(false)

const intervalOptions = [
  { label: '每 1 分钟', value: 60 },
  { label: '每 3 分钟', value: 180 },
  { label: '每 5 分钟', value: 300 },
  { label: '每 10 分钟', value: 600 },
  { label: '每 30 分钟', value: 1800 },
]

async function refreshWatchStatus() {
  watchStatus.value = await commands.getWatchLaterWatchStatus()
}

async function handleCheckNow() {
  checking.value = true
  try {
    const res = await commands.triggerWatchLaterWatchCheck()
    await refreshWatchStatus()
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      return
    }
    const data = res.data
    if (data.added_count > 0) {
      message.success(`检测到 ${data.added_count} 个新增稍后再看，已自动加入下载队列`)
      await getWatchLaterInfo(currentPage.value)
    } else if (data.initialized) {
      message.success('已初始化稍后再看监控基线，后续新增视频将自动下载')
    } else {
      message.info('已检查稍后再看，暂无新增视频')
    }
  } finally {
    checking.value = false
  }
}

async function handleRefreshList() {
  refreshing.value = true
  try {
    await getWatchLaterInfo(currentPage.value)
  } finally {
    refreshing.value = false
  }
}

onMounted(async () => {
  await refreshWatchStatus()
})

watch(
  () => [store.config?.auto_download_watch_later_enabled, store.config?.auto_download_watch_later_interval_sec],
  () => {
    setTimeout(() => {
      void refreshWatchStatus()
    }, 600)
  },
)

const currentPage = ref<number>(1)

const pageCount = computed<number>(() => {
  if (watchLaterInfo.value === undefined) {
    return 1
  }
  return Math.ceil(watchLaterInfo.value.count / 20)
})

const watchLaterCardRefs = useTemplateRef<InstanceType<typeof WatchLaterCard>[]>('watchLaterCardRefs')
const watchLaterCardRefsMap = computed<Map<number, InstanceType<typeof WatchLaterCard>>>(() => {
  const map = new Map<number, InstanceType<typeof WatchLaterCard>>()
  watchLaterCardRefs.value?.forEach((card) => map.set(card.media.aid, card))
  return map
})

const selectionOptions = createSelectionOptions('.watch-later-panel-selection-container')
const isMobile = useIsMobile()
const selectionAreaRef = useTemplateRef('selectionAreaRef')
const { selectedIds, updateSelectedIds, unselectAll } = useEpisodeSelection()
const checkedIds = ref<Set<number>>(new Set())

watch(watchLaterInfo, () => {
  selectedIds.value.clear()
  checkedIds.value.clear()
  selectionAreaRef.value?.selection?.clearSelection()
  selectionAreaRef.value?.$el.scrollTo({ top: 0, behavior: 'instant' })
})

const { dropdownX, dropdownY, dropdownShowing, dropdownOptions, showDropdown } = useEpisodeDropdown(
  () => {
    selectedIds.value.forEach((aid) => checkedIds.value.add(aid))
    dropdownShowing.value = false
  },
  () => {
    selectedIds.value.forEach((aid) => checkedIds.value.delete(aid))
    dropdownShowing.value = false
  },
  () => {
    watchLaterInfo.value.list?.forEach((media) => selectedIds.value.add(media.aid))
    dropdownShowing.value = false
  },
)

const { downloadEpisode, checkboxChecked, handleCheckboxClick, handleContextMenu } = useWatchLaterCard(
  async (media: MediaInWatchLater) => {
    await downloadNormalEpisode(media.aid)
  },
  (media: MediaInWatchLater) => {
    return checkedIds.value.has(media.aid)
  },
  (media: MediaInWatchLater) => {
    const checked = checkedIds.value.has(media.aid)
    if (checked) {
      checkedIds.value.delete(media.aid)
    } else {
      checkedIds.value.add(media.aid)
    }
  },
  (media: MediaInWatchLater) => {
    if (selectedIds.value.has(media.aid)) {
      return
    }

    selectedIds.value.clear()
    selectedIds.value.add(media.aid)
    const selection = selectionAreaRef.value?.selection
    if (selection) {
      selection.clearSelection()
      selection.select(`[data-key="${media.aid}"]`)
    }
  },
)

async function downloadNormalEpisode(aid: number) {
  // 获取普通视频信息，用于创建下载任务
  const getNormalInfoResult = await commands.getNormalInfo({ Aid: aid })
  if (getNormalInfoResult.status === 'error') {
    console.error(getNormalInfoResult.error)
    return
  }
  // 创建下载任务
  await commands.createDownloadTasks({ Normal: { info: getNormalInfoResult.data, aid_cid_pairs: [[aid, null]] } })
}

async function downloadCheckedEpisodes() {
  for (const aid of checkedIds.value) {
    // 创建下载任务
    await downloadNormalEpisode(aid)
    // 播放下载动画
    const card = watchLaterCardRefsMap.value.get(aid)
    if (card !== undefined) {
      card.playDownloadAnimation()
    }
    await new Promise((resolve) => setTimeout(resolve, 200))
  }
}

async function getWatchLaterInfo(page: number) {
  currentPage.value = page
  const result = await commands.getWatchLaterInfo(page)
  if (result.status === 'error') {
    console.error(result.error)
    return
  }
  watchLaterInfo.value = result.data
}

function useWatchLaterCard(
  downloadEpisode: (media: MediaInWatchLater) => Promise<void>,
  checkboxChecked: (media: MediaInWatchLater) => boolean,
  handleCheckboxClick: (media: MediaInWatchLater) => void,
  handleContextMenu: (media: MediaInWatchLater) => void,
) {
  return {
    downloadEpisode,
    checkboxChecked,
    handleCheckboxClick,
    handleContextMenu,
  }
}
</script>

<template>
  <div class="flex flex-col h-full select-none overflow-auto">
    <SelectionArea ref="selectionAreaRef" :options="selectionOptions" @move="updateSelectedIds" @start="unselectAll" />
    <div
      v-if="store.config !== undefined"
      class="flex flex-wrap items-center gap-2 px-3 py-2 border-b border-solid border-gray-200 dark:border-zinc-800 bg-[#F9FAFB] dark:bg-[#18181C] text-xs">
      <div class="flex items-center gap-2">
        <n-switch v-model:value="store.config.auto_download_watch_later_enabled" size="small" />
        <span class="font-bold text-sm">新增稍后再看自动下载</span>
      </div>

      <template v-if="store.config.auto_download_watch_later_enabled">
        <n-tag size="small" type="success" :bordered="false">
          {{
            intervalOptions.find((o) => o.value === store.config?.auto_download_watch_later_interval_sec)?.label ??
            `每 ${store.config.auto_download_watch_later_interval_sec} 秒`
          }}
        </n-tag>
        <n-tag v-if="watchStatus" size="small" type="info" :bordered="false">
          已自动入队 {{ watchStatus.total_auto_downloaded }} 个
        </n-tag>
        <span v-if="watchStatus?.last_check_ts" class="text-gray-500 dark:text-gray-400">
          上次检查:
          <n-time unix :time="watchStatus.last_check_ts" type="relative" />
        </span>
        <n-tag v-if="watchStatus?.last_error" size="small" type="error" :title="watchStatus.last_error">检查异常</n-tag>
      </template>
      <span v-else class="text-gray-500 dark:text-gray-400">
        开启后仅自动下载后续新加入「稍后再看」的视频（不回溯旧列表）
      </span>

      <div class="ml-auto flex items-center gap-1.5">
        <n-tag
          size="small"
          :type="store.config.auto_download_watch_later_enabled ? 'success' : 'default'"
          :bordered="false">
          <span class="inline-flex items-center gap-1">
            <span
              class="w-1.5 h-1.5 rounded-full"
              :class="store.config.auto_download_watch_later_enabled ? 'bg-green-500 animate-pulse' : 'bg-gray-400'" />
            {{ store.config.auto_download_watch_later_enabled ? '监控中' : '未监控' }}
          </span>
        </n-tag>
        <n-button size="tiny" :loading="refreshing" @click="handleRefreshList">刷新列表</n-button>
        <n-button size="tiny" @click="configModalShowing = true">监控设置</n-button>
        <n-button size="tiny" type="primary" secondary :loading="checking" @click="handleCheckNow">立即检查</n-button>
      </div>
    </div>

    <div
      class="watch-later-panel-selection-container flex flex-col flex-1 px-2 overflow-auto"
      @contextmenu="showDropdown">
      <div class="animate-pulse text-violet dark:text-violet-400 pc-selection-hint">左键拖动进行框选，右键打开菜单</div>
      <div class="flex flex-wrap gap-2">
        <template v-for="media in watchLaterInfo.list" :key="media.aid">
          <WatchLaterCard
            v-if="media.redirect_url === null"
            ref="watchLaterCardRefs"
            :data-key="media.aid"
            :class="[
              'selectable border border-solid border-transparent',
              selectedIds.has(media.aid) ? 'selected shadow-md' : 'hover:bg-gray-1 dark:hover:bg-white/6',
            ]"
            :media="media"
            :download-episode="downloadEpisode"
            :checkbox-checked="checkboxChecked"
            :handle-checkbox-click="handleCheckboxClick"
            :handle-context-menu="handleContextMenu"
            :search="searchPaneRef?.search" />
          <WatchLaterCard
            v-else
            class="border border-solid border-transparent hover:border-gray-3 dark:hover:border-zinc-700"
            :media="media"
            :search="searchPaneRef?.search" />
        </template>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2 m-2 box-border">
      <n-pagination
        :simple="isMobile"
        :page-count="pageCount"
        :page="currentPage"
        @update:page="getWatchLaterInfo($event)" />
      <n-button class="ml-auto" size="small" type="primary" @click="downloadCheckedEpisodes">下载勾选视频</n-button>
    </div>

    <n-dropdown
      placement="bottom-start"
      trigger="manual"
      :x="dropdownX"
      :y="dropdownY"
      :options="dropdownOptions"
      :show="dropdownShowing"
      :on-clickoutside="() => (dropdownShowing = false)" />

    <n-modal v-if="store.config !== undefined" v-model:show="configModalShowing">
      <n-dialog
        :showIcon="false"
        title="稍后再看自动下载设置"
        style="width: 440px; max-width: 95vw"
        @close="configModalShowing = false">
        <div class="flex flex-col gap-4">
          <div class="flex items-center justify-between">
            <span class="font-medium">启用自动监控</span>
            <n-switch v-model:value="store.config.auto_download_watch_later_enabled" />
          </div>

          <div class="flex items-center justify-between gap-4">
            <span class="font-medium whitespace-nowrap">检查间隔</span>
            <n-select
              v-model:value="store.config.auto_download_watch_later_interval_sec"
              size="small"
              :options="intervalOptions"
              style="width: 160px" />
          </div>

          <div class="text-xs text-gray-500 dark:text-gray-400">
            开启后会在后台定时拉取「稍后再看」列表，仅自动下载后续新增的普通视频或番剧，不会下载开启前已存在的旧列表。
          </div>

          <div class="flex justify-end">
            <n-button type="primary" size="small" @click="configModalShowing = false">完成</n-button>
          </div>
        </div>
      </n-dialog>
    </n-modal>
  </div>
</template>

<style scoped>
.watch-later-panel-selection-container .selected {
  background-color: var(--bvd-selected-bg);
  border-color: var(--bvd-selected-border);
}
</style>
