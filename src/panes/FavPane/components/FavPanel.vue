<script setup lang="ts">
import { computed, inject, onMounted, ref, useTemplateRef, watch } from 'vue'
import { commands, FavFolders, Folder, FavInfo, FavWatchStatus, MediaInFav } from '../../../bindings.ts'
import { SelectionArea } from '@viselect/vue'
import { useIsMobile } from '../../../composables/useIsMobile.ts'
import { createSelectionOptions, useEpisodeDropdown, useEpisodeSelection } from '../../../utils.tsx'
import {
  NButton,
  NCheckbox,
  NCheckboxGroup,
  NDialog,
  NDropdown,
  NModal,
  NPagination,
  NSelect,
  NSwitch,
  NTag,
  NTime,
  SelectOption,
  useMessage,
} from 'naive-ui'
import { searchPaneRefKey } from '../../../injection_keys.ts'
import { useStore } from '../../../store.ts'
import FavCard from './FavCard.vue'

const favInfo = defineModel<FavInfo>('favInfo', { required: true })

const store = useStore()
const message = useMessage()
const searchPaneRef = inject(searchPaneRefKey)

const favWatchStatus = ref<FavWatchStatus>()
const favWatchChecking = ref(false)
const favWatchConfigShowing = ref(false)

const intervalOptions = [
  { label: '每 1 分钟', value: 60 },
  { label: '每 3 分钟', value: 180 },
  { label: '每 5 分钟', value: 300 },
  { label: '每 10 分钟', value: 600 },
  { label: '每 30 分钟', value: 1800 },
]

async function refreshFavWatchStatus() {
  favWatchStatus.value = await commands.getFavWatchStatus()
}

async function handleCheckNow() {
  favWatchChecking.value = true
  try {
    const res = await commands.triggerFavWatchCheck()
    await refreshFavWatchStatus()
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      return
    }
    const data = res.data
    if (data.added_count > 0) {
      message.success(`检测到 ${data.added_count} 个新增收藏，已自动加入下载队列`)
      await getFav(currentPage.value)
    } else if (data.initialized_count > 0) {
      message.success(`已初始化 ${data.initialized_count} 个收藏夹监控基线，后续新增收藏将自动下载`)
    } else {
      message.info(`已检查 ${data.checked_folders} 个收藏夹，暂无新增收藏`)
    }
  } finally {
    favWatchChecking.value = false
  }
}

const favFolders = ref<FavFolders>()
const selectedMediaListId = ref<number>(favInfo.value.info.id)
const currentPage = ref<number>(1)

const selectedFolder = computed<Folder | undefined>(() => {
  return favFolders.value?.list.find((folder) => folder.id === selectedMediaListId.value)
})

const selectOptions = computed<SelectOption[]>(() => {
  if (favFolders.value === undefined) {
    return []
  }
  return favFolders.value.list.map((folder) => ({
    label: folder.title,
    value: folder.id,
  }))
})

const pageCount = computed<number>(() => {
  if (selectedFolder.value === undefined) {
    return 1
  }
  return Math.ceil(selectedFolder.value.media_count / 36)
})

onMounted(async () => {
  await refreshFavWatchStatus()
  const result = await commands.getFavFolders(favInfo.value.info.mid)
  if (result.status === 'error') {
    console.error(result.error)
    return
  }
  favFolders.value = result.data
})

watch(
  () => [store.config?.auto_download_fav_enabled, store.config?.auto_download_fav_interval_sec],
  () => {
    setTimeout(() => {
      void refreshFavWatchStatus()
    }, 600)
  },
)

watch(
  () => selectedMediaListId.value,
  () => {
    if (favFolders.value === undefined) {
      return
    }
    getFav(1)
  },
)

async function getFav(page: number) {
  currentPage.value = page
  const result = await commands.getFavInfo({ media_list_id: selectedMediaListId.value, pn: page })
  if (result.status === 'error') {
    console.error(result.error)
    return
  }
  favInfo.value = result.data
}

const favCardRefs = useTemplateRef<InstanceType<typeof FavCard>[]>('favCardRefs')
const favCardRefsMap = computed<Map<number, InstanceType<typeof FavCard>>>(() => {
  const map = new Map<number, InstanceType<typeof FavCard>>()
  favCardRefs.value?.forEach((card) => map.set(card.media.id, card))
  return map
})

const selectionOptions = createSelectionOptions('.fav-panel-selection-container')
const isMobile = useIsMobile()
const selectionAreaRef = useTemplateRef('selectionAreaRef')
const { selectedIds, updateSelectedIds, unselectAll } = useEpisodeSelection()
const checkedIds = ref<Set<number>>(new Set())

watch(favInfo, async () => {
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
    favInfo.value.medias
      ?.filter((media) => media.attr === 0 && media.type === 2)
      .forEach((media) => selectedIds.value.add(media.id))
    dropdownShowing.value = false
  },
)

const { downloadEpisode, checkboxChecked, handleCheckboxClick, handleContextMenu } = useFavCard(
  async (media: MediaInFav) => {
    await downloadNormalEpisode(media.id)
  },
  (media: MediaInFav) => {
    return checkedIds.value.has(media.id)
  },
  (media: MediaInFav) => {
    const checked = checkedIds.value.has(media.id)
    if (checked) {
      checkedIds.value.delete(media.id)
    } else {
      checkedIds.value.add(media.id)
    }
  },
  (media: MediaInFav) => {
    if (selectedIds.value.has(media.id)) {
      return
    }

    selectedIds.value.clear()
    selectedIds.value.add(media.id)
    const selection = selectionAreaRef.value?.selection
    if (selection) {
      selection.clearSelection()
      selection.select(`[data-key="${media.id}"]`)
    }
  },
)

async function downloadNormalEpisode(aid: number) {
  // 获取普通视频信息，用于创建下载任务
  const result = await commands.getNormalInfo({ Aid: aid })
  if (result.status === 'error') {
    console.error(result.error)
    return
  }
  // 创建下载任务
  await commands.createDownloadTasks({ Normal: { info: result.data, aid_cid_pairs: [[aid, null]] } })
}

async function downloadCheckedEpisodes() {
  for (const aid of checkedIds.value) {
    // 创建下载任务
    await downloadNormalEpisode(aid)
    // 播放下载动画
    const card = favCardRefsMap.value.get(aid)
    if (card !== undefined) {
      card.playDownloadAnimation()
    }
    await new Promise((resolve) => setTimeout(resolve, 200))
  }
}

function useFavCard(
  downloadEpisode: (media: MediaInFav) => Promise<void>,
  checkboxChecked: (media: MediaInFav) => boolean,
  handleCheckboxClick: (media: MediaInFav) => void,
  handleContextMenu: (media: MediaInFav) => void,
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
        <n-switch v-model:value="store.config.auto_download_fav_enabled" size="small" />
        <span class="font-bold text-sm">新增收藏自动下载</span>
      </div>

      <template v-if="store.config.auto_download_fav_enabled">
        <n-tag size="small" type="success" :bordered="false">
          {{
            intervalOptions.find((o) => o.value === store.config?.auto_download_fav_interval_sec)?.label ??
            `每 ${store.config.auto_download_fav_interval_sec} 秒`
          }}
        </n-tag>
        <n-tag size="small" :bordered="false">
          {{
            store.config.auto_download_fav_folder_ids.length > 0
              ? `监控 ${store.config.auto_download_fav_folder_ids.length} 个收藏夹`
              : '监控全部收藏夹'
          }}
        </n-tag>
        <n-tag v-if="favWatchStatus" size="small" type="info" :bordered="false">
          已自动入队 {{ favWatchStatus.total_auto_downloaded }} 个
        </n-tag>
        <span v-if="favWatchStatus?.last_check_ts" class="text-gray-500 dark:text-gray-400">
          上次检查:
          <n-time unix :time="favWatchStatus.last_check_ts" type="relative" />
        </span>
        <n-tag v-if="favWatchStatus?.last_error" size="small" type="error" :title="favWatchStatus.last_error">
          检查异常
        </n-tag>
      </template>
      <span v-else class="text-gray-500 dark:text-gray-400">开启后仅自动下载后续新增的收藏（不回溯旧收藏）</span>

      <div class="ml-auto flex items-center gap-1.5">
        <n-tag size="small" :type="store.config.auto_download_fav_enabled ? 'success' : 'default'" :bordered="false">
          <span class="inline-flex items-center gap-1">
            <span
              class="w-1.5 h-1.5 rounded-full"
              :class="store.config.auto_download_fav_enabled ? 'bg-green-500 animate-pulse' : 'bg-gray-400'" />
            {{ store.config.auto_download_fav_enabled ? '监控中' : '未监控' }}
          </span>
        </n-tag>
        <n-button size="tiny" @click="favWatchConfigShowing = true">监控设置</n-button>
        <n-button size="tiny" type="primary" secondary :loading="favWatchChecking" @click="handleCheckNow">
          立即检查
        </n-button>
      </div>
    </div>

    <div class="fav-panel-selection-container flex flex-col flex-1 px-2 overflow-auto" @contextmenu="showDropdown">
      <div class="animate-pulse text-violet dark:text-violet-400 pc-selection-hint">左键拖动进行框选，右键打开菜单</div>
      <div class="flex flex-wrap gap-2">
        <template v-for="media in favInfo.medias" :key="media.id">
          <FavCard
            v-if="media.attr === 0 && media.type === 2"
            ref="favCardRefs"
            :data-key="media.id"
            :class="[
              'selectable border border-solid border-transparent',
              selectedIds.has(media.id) ? 'selected shadow-md' : 'hover:bg-gray-1 dark:hover:bg-white/6',
            ]"
            :media="media"
            :download-episode="downloadEpisode"
            :checkbox-checked="checkboxChecked"
            :handle-checkbox-click="handleCheckboxClick"
            :handle-context-menu="handleContextMenu"
            :search="searchPaneRef?.search" />

          <FavCard
            v-else-if="media.attr === 0 && media.type === 24"
            ref="favCardRefs"
            class="border border-solid border-transparent hover:border-gray-3 dark:hover:border-zinc-700"
            :media="media"
            :search="searchPaneRef?.search" />

          <FavCard
            v-else
            ref="favCardRefs"
            class="border border-solid border-transparent hover:border-gray-3 dark:hover:border-zinc-700"
            :media="media" />
        </template>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2 m-2 box-border">
      <n-pagination :simple="isMobile" :page-count="pageCount" :page="currentPage" @update:page="getFav($event)" />
      <n-select class="w-40% min-w-36" size="small" v-model:value="selectedMediaListId" :options="selectOptions" />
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

    <n-modal v-if="store.config !== undefined" v-model:show="favWatchConfigShowing">
      <n-dialog
        :showIcon="false"
        title="新增收藏自动下载设置"
        style="width: 480px; max-width: 95vw"
        @close="favWatchConfigShowing = false">
        <div class="flex flex-col gap-4">
          <div class="flex items-center justify-between">
            <span class="font-medium">启用自动监控</span>
            <n-switch v-model:value="store.config.auto_download_fav_enabled" />
          </div>

          <div class="flex items-center justify-between gap-4">
            <span class="font-medium whitespace-nowrap">检查间隔</span>
            <n-select
              v-model:value="store.config.auto_download_fav_interval_sec"
              size="small"
              :options="intervalOptions"
              style="width: 160px" />
          </div>

          <div class="flex flex-col gap-2">
            <div class="flex items-center justify-between">
              <span class="font-medium">监控的收藏夹</span>
              <n-button
                v-if="store.config.auto_download_fav_folder_ids.length > 0"
                size="tiny"
                text
                type="primary"
                @click="store.config.auto_download_fav_folder_ids = []">
                恢复全部监控
              </n-button>
            </div>
            <div class="text-xs text-gray-500 dark:text-gray-400">
              不勾选任何收藏夹时，默认监控全部个人创建的收藏夹。
            </div>
            <n-checkbox-group
              v-if="favFolders !== undefined"
              v-model:value="store.config.auto_download_fav_folder_ids"
              class="max-h-48 overflow-auto border border-solid border-gray-200 dark:border-zinc-700 rounded p-2">
              <div class="flex flex-col gap-1.5">
                <n-checkbox v-for="folder in favFolders.list" :key="folder.id" :value="folder.id">
                  {{ folder.title }} ({{ folder.media_count }})
                </n-checkbox>
              </div>
            </n-checkbox-group>
          </div>

          <div class="flex justify-end">
            <n-button type="primary" size="small" @click="favWatchConfigShowing = false">完成</n-button>
          </div>
        </div>
      </n-dialog>
    </n-modal>
  </div>
</template>

<style scoped>
.fav-panel-selection-container .selected {
  background-color: var(--bvd-selected-bg);
  border-color: var(--bvd-selected-border);
}
</style>
