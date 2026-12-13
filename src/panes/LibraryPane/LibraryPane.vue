<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import {
  commands,
  DownloadedDirListing,
  DownloadedFileEntry,
  DownloadedVideoItem,
  getDownloadedFileUrl,
} from '../../bindings.ts'
import { useStore } from '../../store.ts'
import {
  PhArrowsClockwise,
  PhDownloadSimple,
  PhFile,
  PhFileAudio,
  PhFileImage,
  PhFileText,
  PhFileVideo,
  PhFolder,
  PhHouse,
  PhList,
  PhMagnifyingGlass,
  PhPlay,
  PhSquaresFour,
  PhX,
} from '@phosphor-icons/vue'
import {
  NBreadcrumb,
  NBreadcrumbItem,
  NButton,
  NEmpty,
  NIcon,
  NInput,
  NInputGroup,
  NSpin,
  NTag,
  NTime,
  useMessage,
} from 'naive-ui'

type ViewMode = 'videos' | 'folders'

type ActivePreview = {
  name: string
  title: string
  rel_path: string
  dir_rel_path: string
  size: number
  is_video: boolean
  is_audio: boolean
  is_image: boolean
  is_text: boolean
  sibling_files: DownloadedFileEntry[]
}

const store = useStore()
const message = useMessage()

const viewMode = ref<ViewMode>('videos')
const loading = ref(false)
const keyword = ref('')
const currentRelPath = ref<string>('')
const videos = ref<DownloadedVideoItem[]>([])
const dirListing = ref<DownloadedDirListing>()
const activePreview = ref<ActivePreview | null>(null)
const textPreviewContent = ref('')
const textPreviewLoading = ref(false)

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
}

const activePreviewUrl = computed(() => {
  if (!activePreview.value) return ''
  return getDownloadedFileUrl(activePreview.value.rel_path, false)
})

const filteredFolders = computed(() => {
  if (!dirListing.value) return []
  const kw = keyword.value.trim().toLowerCase()
  if (!kw) return dirListing.value.dirs
  return dirListing.value.dirs.filter((d) => d.name.toLowerCase().includes(kw))
})

const filteredFiles = computed(() => {
  if (!dirListing.value) return []
  const kw = keyword.value.trim().toLowerCase()
  if (!kw) return dirListing.value.files
  return dirListing.value.files.filter((f) => f.name.toLowerCase().includes(kw))
})

async function loadVideos() {
  loading.value = true
  try {
    const res = await commands.listDownloadedVideos(keyword.value.trim() || null)
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      return
    }
    videos.value = res.data
  } finally {
    loading.value = false
  }
}

async function loadDir(relPath: string | null) {
  loading.value = true
  try {
    const res = await commands.browseDownloadedDir(relPath)
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      return
    }
    dirListing.value = res.data
    currentRelPath.value = res.data.current_rel_path
  } finally {
    loading.value = false
  }
}

async function refresh() {
  if (viewMode.value === 'videos') {
    await loadVideos()
  } else {
    await loadDir(currentRelPath.value || null)
  }
}

async function openPreviewFromVideo(item: DownloadedVideoItem) {
  textPreviewContent.value = ''
  activePreview.value = {
    name: item.name,
    title: item.title,
    rel_path: item.rel_path,
    dir_rel_path: item.dir_rel_path,
    size: item.size,
    is_video: item.is_video,
    is_audio: item.is_audio,
    is_image: false,
    is_text: false,
    sibling_files: item.sibling_files,
  }
}

async function openPreviewFromFile(file: DownloadedFileEntry, siblingFiles: DownloadedFileEntry[]) {
  textPreviewContent.value = ''
  const lastSlash = file.rel_path.lastIndexOf('/')
  const dirRel = lastSlash >= 0 ? file.rel_path.slice(0, lastSlash) : ''

  activePreview.value = {
    name: file.name,
    title: file.name,
    rel_path: file.rel_path,
    dir_rel_path: dirRel,
    size: file.size,
    is_video: file.is_video,
    is_audio: file.is_audio,
    is_image: file.is_image,
    is_text: file.is_text,
    sibling_files: siblingFiles,
  }

  if (file.is_text && !file.is_video && !file.is_audio && !file.is_image) {
    textPreviewLoading.value = true
    try {
      const resp = await fetch(getDownloadedFileUrl(file.rel_path, false))
      if (resp.ok) {
        const text = await resp.text()
        textPreviewContent.value =
          text.length > 200_000 ? `${text.slice(0, 200_000)}\n\n... (内容过长已截断，请下载查看完整文件)` : text
      }
    } finally {
      textPreviewLoading.value = false
    }
  }
}

async function jumpToFolder(relPath: string) {
  viewMode.value = 'folders'
  await loadDir(relPath || null)
}

function handleSearch() {
  if (viewMode.value === 'videos') {
    loadVideos()
  }
}

watch(viewMode, (mode) => {
  if (mode === 'videos') {
    loadVideos()
  } else {
    loadDir(currentRelPath.value || null)
  }
})

watch(
  () => store.currentNavName,
  (nav) => {
    if (nav === 'library') {
      refresh()
    }
  },
)

watch(
  () => store.config?.download_dir,
  () => {
    currentRelPath.value = ''
    if (store.currentNavName === 'library') {
      refresh()
    }
  },
)

onMounted(() => {
  loadVideos()
})
</script>

<template>
  <div class="h-full flex flex-col overflow-hidden bg-white select-text">
    <div class="flex flex-wrap items-center gap-2 p-2 border-b border-solid border-gray-200 bg-[#FAFAFA] flex-shrink-0">
      <div class="flex items-center gap-1">
        <n-button size="small" :type="viewMode === 'videos' ? 'primary' : 'default'" @click="viewMode = 'videos'">
          <template #icon>
            <n-icon><PhSquaresFour /></n-icon>
          </template>
          媒体库
        </n-button>
        <n-button size="small" :type="viewMode === 'folders' ? 'primary' : 'default'" @click="viewMode = 'folders'">
          <template #icon>
            <n-icon><PhList /></n-icon>
          </template>
          文件夹
        </n-button>
      </div>

      <n-input-group class="flex-1 min-w-48 max-w-96">
        <n-input
          v-model:value="keyword"
          size="small"
          clearable
          :placeholder="viewMode === 'videos' ? '搜索已下载视频文件名或目录...' : '过滤当前目录...'"
          @keyup.enter="handleSearch"
          @clear="handleSearch" />
        <n-button v-if="viewMode === 'videos'" size="small" type="primary" @click="handleSearch">
          <template #icon>
            <n-icon><PhMagnifyingGlass /></n-icon>
          </template>
        </n-button>
      </n-input-group>

      <n-tag
        v-if="store.config?.download_dir"
        size="small"
        :bordered="false"
        class="max-w-72 truncate"
        :title="store.config.download_dir">
        目录: {{ store.config.download_dir }}
      </n-tag>

      <n-button size="small" :loading="loading" @click="refresh">
        <template #icon>
          <n-icon><PhArrowsClockwise /></n-icon>
        </template>
        刷新
      </n-button>
    </div>

    <div v-if="activePreview" class="border-b border-solid border-gray-200 bg-gray-50 p-3 flex-shrink-0">
      <div class="flex flex-wrap items-center gap-2 mb-2">
        <span class="font-bold text-sm truncate" :title="activePreview.name">{{ activePreview.name }}</span>
        <n-tag size="tiny" :bordered="false">{{ formatSize(activePreview.size) }}</n-tag>
        <span class="text-xs text-gray-500 truncate flex-1" :title="activePreview.rel_path">
          {{ activePreview.rel_path }}
        </span>

        <n-button size="tiny" secondary @click="jumpToFolder(activePreview.dir_rel_path)">
          <template #icon>
            <n-icon><PhFolder /></n-icon>
          </template>
          所在文件夹
        </n-button>
        <a
          :href="getDownloadedFileUrl(activePreview.rel_path, true)"
          :download="activePreview.name"
          class="no-underline">
          <n-button size="tiny" type="primary">
            <template #icon>
              <n-icon><PhDownloadSimple /></n-icon>
            </template>
            下载到本地
          </n-button>
        </a>
        <n-button size="tiny" quaternary @click="activePreview = null">
          <template #icon>
            <n-icon><PhX /></n-icon>
          </template>
          关闭
        </n-button>
      </div>

      <div class="bg-black rounded overflow-hidden flex items-center justify-center">
        <video
          v-if="activePreview.is_video"
          :key="activePreviewUrl"
          :src="activePreviewUrl"
          controls
          autoplay
          class="w-full max-h-[42vh]" />
        <div v-else-if="activePreview.is_audio" class="w-full p-4 bg-gray-900">
          <audio :key="activePreviewUrl" :src="activePreviewUrl" controls autoplay class="w-full" />
        </div>
        <img v-else-if="activePreview.is_image" :src="activePreviewUrl" class="max-h-[42vh] object-contain" alt="" />
        <n-spin v-else-if="activePreview.is_text" :show="textPreviewLoading" class="w-full">
          <pre
            class="w-full max-h-[36vh] overflow-auto bg-gray-900 text-gray-100 text-xs p-3 m-0 whitespace-pre-wrap break-all"
            >{{ textPreviewContent }}</pre
          >
        </n-spin>
      </div>

      <div v-if="activePreview.sibling_files.length > 1" class="mt-2 flex flex-wrap items-center gap-1.5">
        <span class="text-xs text-gray-500">同目录文件:</span>
        <div
          v-for="sf in activePreview.sibling_files"
          :key="sf.rel_path"
          class="inline-flex items-center gap-1 rounded border border-solid px-1.5 py-0.5 text-xs"
          :class="sf.rel_path === activePreview.rel_path ? 'border-sky-400 bg-sky-50' : 'border-gray-200 bg-white'">
          <span
            class="cursor-pointer hover:text-sky-600 max-w-44 truncate"
            :title="sf.name"
            @click="
              sf.is_video || sf.is_audio || sf.is_image || sf.is_text
                ? openPreviewFromFile(sf, activePreview.sibling_files)
                : undefined
            ">
            {{ sf.name }}
          </span>
          <a
            :href="getDownloadedFileUrl(sf.rel_path, true)"
            :download="sf.name"
            class="text-gray-500 hover:text-sky-600 flex items-center"
            title="下载到本地">
            <n-icon size="14"><PhDownloadSimple /></n-icon>
          </a>
        </div>
      </div>
    </div>

    <div class="flex-1 overflow-auto p-3">
      <n-spin :show="loading" class="min-h-full">
        <template v-if="viewMode === 'videos'">
          <n-empty
            v-if="!loading && videos.length === 0"
            description="当前下载目录暂无可播放的视频或音频文件"
            class="py-16" />
          <div v-else class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-3">
            <div
              v-for="item in videos"
              :key="item.rel_path"
              class="rounded-lg border border-solid overflow-hidden flex flex-col transition-shadow hover:shadow-md bg-white"
              :class="
                activePreview?.rel_path === item.rel_path ? 'border-sky-500 ring-1 ring-sky-400' : 'border-gray-200'
              ">
              <div
                class="relative aspect-video bg-gray-100 flex items-center justify-center cursor-pointer overflow-hidden group"
                @click="openPreviewFromVideo(item)">
                <img
                  v-if="item.cover_rel_path"
                  :src="getDownloadedFileUrl(item.cover_rel_path, false)"
                  class="w-full h-full object-cover"
                  loading="lazy"
                  alt="" />
                <n-icon v-else size="44" class="text-gray-400">
                  <PhFileVideo v-if="item.is_video" />
                  <PhFileAudio v-else />
                </n-icon>
                <div
                  class="absolute inset-0 bg-black/0 group-hover:bg-black/30 transition-colors flex items-center justify-center">
                  <div
                    class="opacity-0 group-hover:opacity-100 transition-opacity bg-sky-500 text-white rounded-full p-2.5 flex items-center justify-center shadow">
                    <n-icon size="22"><PhPlay weight="fill" /></n-icon>
                  </div>
                </div>
                <n-tag size="tiny" class="absolute bottom-1.5 right-1.5 opacity-90" :bordered="false">
                  {{ formatSize(item.size) }}
                </n-tag>
              </div>

              <div class="p-2.5 flex flex-col gap-1 flex-1">
                <div
                  class="font-bold text-sm line-clamp-2 cursor-pointer hover:text-sky-600"
                  :title="item.name"
                  @click="openPreviewFromVideo(item)">
                  {{ item.name }}
                </div>
                <div class="text-xs text-gray-400 truncate" :title="item.dir_rel_path || '下载根目录'">
                  {{ item.dir_rel_path || '下载根目录' }}
                </div>
                <div class="mt-auto pt-1.5 flex items-center gap-1.5">
                  <n-time class="text-xs text-gray-400" unix :time="item.modified_ts" type="relative" />
                  <n-button class="ml-auto" size="tiny" secondary type="primary" @click="openPreviewFromVideo(item)">
                    <template #icon>
                      <n-icon><PhPlay /></n-icon>
                    </template>
                    播放
                  </n-button>
                  <a :href="getDownloadedFileUrl(item.rel_path, true)" :download="item.name" class="no-underline">
                    <n-button size="tiny">
                      <template #icon>
                        <n-icon><PhDownloadSimple /></n-icon>
                      </template>
                      下载
                    </n-button>
                  </a>
                </div>
              </div>
            </div>
          </div>
        </template>

        <template v-else>
          <div class="flex items-center gap-2 mb-3 flex-wrap">
            <n-breadcrumb>
              <n-breadcrumb-item
                v-for="bc in dirListing?.breadcrumbs ?? []"
                :key="bc.rel_path"
                @click="loadDir(bc.rel_path || null)">
                <span class="inline-flex items-center gap-1 cursor-pointer">
                  <n-icon v-if="bc.rel_path === ''" size="14"><PhHouse /></n-icon>
                  {{ bc.name }}
                </span>
              </n-breadcrumb-item>
            </n-breadcrumb>
          </div>

          <n-empty
            v-if="!loading && filteredFolders.length === 0 && filteredFiles.length === 0"
            description="该目录下暂无内容"
            class="py-16" />

          <div
            v-if="filteredFolders.length > 0"
            class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-2.5 mb-4">
            <div
              v-for="dir in filteredFolders"
              :key="dir.rel_path"
              class="flex items-center gap-2.5 p-2 rounded-lg border border-solid border-gray-200 hover:border-sky-400 hover:bg-sky-50/50 cursor-pointer transition-colors"
              @click="loadDir(dir.rel_path)">
              <div class="w-16 h-10 rounded overflow-hidden bg-gray-100 flex items-center justify-center flex-shrink-0">
                <img
                  v-if="dir.cover_rel_path"
                  :src="getDownloadedFileUrl(dir.cover_rel_path, false)"
                  class="w-full h-full object-cover"
                  loading="lazy"
                  alt="" />
                <n-icon v-else size="22" class="text-sky-500"><PhFolder weight="fill" /></n-icon>
              </div>
              <div class="min-w-0 flex-1">
                <div class="text-sm font-medium truncate" :title="dir.name">{{ dir.name }}</div>
                <n-time class="text-xs text-gray-400" unix :time="dir.modified_ts" type="date" />
              </div>
            </div>
          </div>

          <div
            v-if="filteredFiles.length > 0"
            class="border border-solid border-gray-200 rounded-lg divide-y divide-gray-100">
            <div
              v-for="file in filteredFiles"
              :key="file.rel_path"
              class="flex items-center gap-2.5 px-3 py-2 hover:bg-gray-50">
              <n-icon
                size="20"
                class="flex-shrink-0"
                :class="
                  file.is_video
                    ? 'text-sky-500'
                    : file.is_audio
                      ? 'text-purple-500'
                      : file.is_image
                        ? 'text-amber-500'
                        : 'text-gray-400'
                ">
                <PhFileVideo v-if="file.is_video" />
                <PhFileAudio v-else-if="file.is_audio" />
                <PhFileImage v-else-if="file.is_image" />
                <PhFileText v-else-if="file.is_text" />
                <PhFile v-else />
              </n-icon>
              <span class="text-sm truncate flex-1" :title="file.name">{{ file.name }}</span>
              <n-tag size="tiny" :bordered="false">{{ formatSize(file.size) }}</n-tag>
              <n-button
                v-if="file.is_video || file.is_audio || file.is_image || file.is_text"
                size="tiny"
                secondary
                type="primary"
                @click="openPreviewFromFile(file, dirListing?.files ?? [])">
                <template #icon>
                  <n-icon><PhPlay /></n-icon>
                </template>
                {{ file.is_video || file.is_audio ? '播放' : '预览' }}
              </n-button>
              <a :href="getDownloadedFileUrl(file.rel_path, true)" :download="file.name" class="no-underline">
                <n-button size="tiny">
                  <template #icon>
                    <n-icon><PhDownloadSimple /></n-icon>
                  </template>
                  下载
                </n-button>
              </a>
            </div>
          </div>
        </template>
      </n-spin>
    </div>
  </div>
</template>
