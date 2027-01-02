<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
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
  PhSkipBack,
  PhSkipForward,
  PhSquaresFour,
  PhSubtitles,
  PhTrash,
} from '@phosphor-icons/vue'
import {
  NAlert,
  NBreadcrumb,
  NBreadcrumbItem,
  NButton,
  NCheckbox,
  NDialog,
  NEmpty,
  NIcon,
  NInput,
  NInputGroup,
  NModal,
  NSelect,
  NSpin,
  NSwitch,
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
  duration_sec: number | null
  width: number | null
  height: number | null
  video_codec: string | null
  audio_codec: string | null
  fps: number | null
  bitrate_kbps: number | null
  sibling_files: DownloadedFileEntry[]
}

type SubtitleTrack = {
  label: string
  rel_path: string
  vttUrl: string
}

type DeleteTarget = {
  name: string
  rel_path: string
  dir_rel_path: string
  is_dir: boolean
}

const SPEED_KEY = 'bvd_player_playback_rate'
const VOLUME_KEY = 'bvd_player_volume'
const AUTO_NEXT_KEY = 'bvd_player_auto_next'

const playbackRates = [0.5, 0.75, 1, 1.25, 1.5, 2]

const store = useStore()
const message = useMessage()

const viewMode = ref<ViewMode>('videos')
const loading = ref(false)
const keyword = ref('')
const currentRelPath = ref<string>('')
const videos = ref<DownloadedVideoItem[]>([])
const dirListing = ref<DownloadedDirListing>()

const playerModalShowing = ref(false)
const activePreview = ref<ActivePreview | null>(null)
const videoElRef = ref<HTMLVideoElement | null>(null)
const audioElRef = ref<HTMLAudioElement | null>(null)
const playbackError = ref<string>('')
const playbackRate = ref<number>(Number(localStorage.getItem(SPEED_KEY) || '1') || 1)
const savedVolume = ref<number>(Math.min(1, Math.max(0, Number(localStorage.getItem(VOLUME_KEY) ?? '1'))))
const autoNext = ref<boolean>(localStorage.getItem(AUTO_NEXT_KEY) !== '0')

const subtitleTracks = ref<SubtitleTrack[]>([])
const activeSubtitlePath = ref<string>('')
const siblingVideosOnly = ref<boolean>(true)
const runtimeWidth = ref<number | null>(null)
const runtimeHeight = ref<number | null>(null)
const runtimeDurationSec = ref<number | null>(null)

const textPreviewContent = ref('')
const textPreviewLoading = ref(false)

const deleteModalShowing = ref(false)
const deleteTarget = ref<DeleteTarget | null>(null)
const deleteWholeFolder = ref(false)
const deleting = ref(false)

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
}

function formatDuration(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds <= 0) {
    return ''
  }
  const total = Math.round(seconds)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h > 0) {
    return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
}

function getResolutionLabel(width: number, height: number): string {
  const shortSide = Math.min(width, height)
  if (shortSide >= 4320) return '8K'
  if (shortSide >= 2160) return '4K'
  if (shortSide >= 1440) return '2K'
  if (shortSide >= 1080) return '1080P'
  if (shortSide >= 720) return '720P'
  if (shortSide >= 480) return '480P'
  if (shortSide >= 360) return '360P'
  return ''
}

function getCoverResolutionBadge(item: DownloadedVideoItem): string {
  if (!item.is_video || !item.width || !item.height) return ''
  return getResolutionLabel(item.width, item.height) || `${Math.min(item.width, item.height)}P`
}

function formatBitrate(kbps: number): string {
  if (kbps >= 1000) {
    return `${(kbps / 1000).toFixed(2)} Mbps`
  }
  return `${kbps} kbps`
}

const playerMediaSpecs = computed<Array<{ label: string; type?: 'info' | 'success' | 'warning' | 'default' }>>(() => {
  const preview = activePreview.value
  if (!preview || (!preview.is_video && !preview.is_audio)) return []

  const tags: Array<{ label: string; type?: 'info' | 'success' | 'warning' | 'default' }> = []
  const w = preview.width ?? runtimeWidth.value
  const h = preview.height ?? runtimeHeight.value
  if (preview.is_video && w && h) {
    const resLabel = getResolutionLabel(w, h)
    tags.push({
      label: resLabel ? `${w}×${h} (${resLabel})` : `${w}×${h}`,
      type: 'info',
    })
  }
  if (preview.is_video && preview.fps) {
    const fpsText = Number.isInteger(preview.fps) ? `${preview.fps}` : preview.fps.toFixed(2).replace(/\.?0+$/, '')
    tags.push({ label: `${fpsText} fps`, type: 'default' })
  }
  if (preview.video_codec) {
    tags.push({ label: `视频: ${preview.video_codec}`, type: 'success' })
  }
  if (preview.audio_codec) {
    tags.push({ label: `音频: ${preview.audio_codec}`, type: 'default' })
  }
  const dur = preview.duration_sec ?? runtimeDurationSec.value
  if (dur && dur > 0) {
    tags.push({ label: `时长: ${formatDuration(dur)}`, type: 'default' })
  }
  const bitrateKbps =
    preview.bitrate_kbps ?? (dur && dur > 0 && preview.size > 0 ? Math.round((preview.size * 8) / (dur * 1000)) : null)
  if (bitrateKbps && bitrateKbps > 0) {
    tags.push({ label: `码率: ${formatBitrate(bitrateKbps)}`, type: 'default' })
  }
  const extMatch = preview.name.match(/\.([^.]+)$/)
  if (extMatch) {
    tags.push({ label: extMatch[1].toUpperCase(), type: 'default' })
  }
  return tags
})

const filteredSiblingFiles = computed<DownloadedFileEntry[]>(() => {
  if (!activePreview.value) return []
  if (siblingVideosOnly.value) {
    return activePreview.value.sibling_files.filter((sf) => sf.is_video)
  }
  return activePreview.value.sibling_files
})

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

const playlist = computed<Array<{ rel_path: string; open: () => void }>>(() => {
  if (viewMode.value === 'videos') {
    return videos.value.map((item) => ({
      rel_path: item.rel_path,
      open: () => openPreviewFromVideo(item),
    }))
  }
  const files = dirListing.value?.files ?? []
  return files
    .filter((f) => f.is_video || f.is_audio)
    .map((file) => ({
      rel_path: file.rel_path,
      open: () => openPreviewFromFile(file, files),
    }))
})

const currentPlaylistIndex = computed(() => {
  if (!activePreview.value) return -1
  return playlist.value.findIndex((item) => item.rel_path === activePreview.value?.rel_path)
})

const hasPrev = computed(() => currentPlaylistIndex.value > 0)
const hasNext = computed(
  () => currentPlaylistIndex.value >= 0 && currentPlaylistIndex.value < playlist.value.length - 1,
)

function playPrev() {
  if (hasPrev.value) {
    playlist.value[currentPlaylistIndex.value - 1].open()
  }
}

function playNext() {
  if (hasNext.value) {
    playlist.value[currentPlaylistIndex.value + 1].open()
  }
}

function revokeSubtitleTracks() {
  for (const track of subtitleTracks.value) {
    URL.revokeObjectURL(track.vttUrl)
  }
  subtitleTracks.value = []
  activeSubtitlePath.value = ''
}

function srtToVtt(srtText: string): string {
  const normalized = srtText.replace(/\r\n/g, '\n').replace(/\r/g, '\n').trim()
  const converted = normalized.replace(/(\d{2}:\d{2}:\d{2}),(\d{3})/g, '$1.$2')
  return `WEBVTT\n\n${converted}\n`
}

async function prepareSubtitles(siblingFiles: DownloadedFileEntry[]) {
  revokeSubtitleTracks()
  const candidates = siblingFiles.filter((f) => {
    const lower = f.name.toLowerCase()
    return lower.endsWith('.srt') || lower.endsWith('.vtt')
  })
  if (candidates.length === 0) return

  const loaded: SubtitleTrack[] = []
  for (const sub of candidates) {
    try {
      const resp = await fetch(getDownloadedFileUrl(sub.rel_path, false))
      if (!resp.ok) continue
      const text = await resp.text()
      const vttText = sub.name.toLowerCase().endsWith('.vtt') ? text : srtToVtt(text)
      const blob = new Blob([vttText], { type: 'text/vtt;charset=utf-8' })
      loaded.push({
        label: sub.name,
        rel_path: sub.rel_path,
        vttUrl: URL.createObjectURL(blob),
      })
    } catch {
      // ignore subtitle load errors
    }
  }
  subtitleTracks.value = loaded
  if (loaded.length > 0) {
    activeSubtitlePath.value = loaded[0].rel_path
  }
}

const activeSubtitleTrack = computed(() => {
  return subtitleTracks.value.find((t) => t.rel_path === activeSubtitlePath.value) ?? null
})

const subtitleOptions = computed(() => [
  { label: '关闭字幕', value: '' },
  ...subtitleTracks.value.map((t) => ({ label: t.label, value: t.rel_path })),
])

function applyRateAndVolume(el: HTMLMediaElement | null) {
  if (!el) return
  el.playbackRate = playbackRate.value
  el.volume = savedVolume.value
}

function onMediaLoaded() {
  playbackError.value = ''
  const el = activePreview.value?.is_video ? videoElRef.value : audioElRef.value
  applyRateAndVolume(el)
  if (el && Number.isFinite(el.duration) && el.duration > 0) {
    runtimeDurationSec.value = Math.round(el.duration)
  }
  if (activePreview.value?.is_video && videoElRef.value) {
    if (videoElRef.value.videoWidth > 0 && videoElRef.value.videoHeight > 0) {
      runtimeWidth.value = videoElRef.value.videoWidth
      runtimeHeight.value = videoElRef.value.videoHeight
    }
  }
}

function setPlaybackRate(rate: number) {
  playbackRate.value = rate
  localStorage.setItem(SPEED_KEY, String(rate))
  const el = activePreview.value?.is_video ? videoElRef.value : audioElRef.value
  if (el) {
    el.playbackRate = rate
  }
}

function onRateChange(e: Event) {
  const el = e.target as HTMLMediaElement
  playbackRate.value = el.playbackRate
  localStorage.setItem(SPEED_KEY, String(el.playbackRate))
}

function onVolumeChange(e: Event) {
  const el = e.target as HTMLMediaElement
  savedVolume.value = el.volume
  localStorage.setItem(VOLUME_KEY, String(el.volume))
}

function onMediaEnded() {
  if (autoNext.value && hasNext.value) {
    playNext()
  }
}

function onMediaError() {
  playbackError.value =
    '浏览器无法解码当前媒体文件（B站 4K/高画质常见为 HEVC 或 AV1 编码，部分浏览器不支持），可下载到本地使用 PotPlayer / VLC / IINA 播放，或在设置中将视频编码优先级调整为 AVC。'
}

watch(autoNext, (val) => {
  localStorage.setItem(AUTO_NEXT_KEY, val ? '1' : '0')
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
  playbackError.value = ''
  textPreviewContent.value = ''
  runtimeWidth.value = null
  runtimeHeight.value = null
  runtimeDurationSec.value = null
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
    duration_sec: item.duration_sec,
    width: item.width,
    height: item.height,
    video_codec: item.video_codec,
    audio_codec: item.audio_codec,
    fps: item.fps,
    bitrate_kbps: item.bitrate_kbps,
    sibling_files: item.sibling_files,
  }
  playerModalShowing.value = true
  if (item.is_video) {
    await prepareSubtitles(item.sibling_files)
  } else {
    revokeSubtitleTracks()
  }
}

async function openPreviewFromFile(file: DownloadedFileEntry, siblingFiles: DownloadedFileEntry[]) {
  playbackError.value = ''
  textPreviewContent.value = ''
  runtimeWidth.value = null
  runtimeHeight.value = null
  runtimeDurationSec.value = null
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
    duration_sec: file.duration_sec,
    width: file.width,
    height: file.height,
    video_codec: file.video_codec,
    audio_codec: file.audio_codec,
    fps: file.fps,
    bitrate_kbps: file.bitrate_kbps,
    sibling_files: siblingFiles,
  }
  playerModalShowing.value = true

  if (file.is_video) {
    await prepareSubtitles(siblingFiles)
  } else {
    revokeSubtitleTracks()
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

function closePlayer() {
  playerModalShowing.value = false
  activePreview.value = null
  playbackError.value = ''
  revokeSubtitleTracks()
}

async function jumpToFolder(relPath: string) {
  closePlayer()
  viewMode.value = 'folders'
  await loadDir(relPath || null)
}

function requestDeleteVideo(item: DownloadedVideoItem) {
  deleteTarget.value = {
    name: item.name,
    rel_path: item.rel_path,
    dir_rel_path: item.dir_rel_path,
    is_dir: false,
  }
  deleteWholeFolder.value = false
  deleteModalShowing.value = true
}

function requestDeleteEntry(name: string, relPath: string, isDir: boolean) {
  deleteTarget.value = {
    name,
    rel_path: relPath,
    dir_rel_path: '',
    is_dir: isDir,
  }
  deleteWholeFolder.value = false
  deleteModalShowing.value = true
}

async function confirmDelete() {
  if (!deleteTarget.value) return
  const targetPath =
    !deleteTarget.value.is_dir && deleteWholeFolder.value && deleteTarget.value.dir_rel_path
      ? deleteTarget.value.dir_rel_path
      : deleteTarget.value.rel_path

  if (
    activePreview.value &&
    (activePreview.value.rel_path === targetPath || activePreview.value.rel_path.startsWith(`${targetPath}/`))
  ) {
    closePlayer()
  }

  deleting.value = true
  try {
    const res = await commands.deleteDownloadedItem(targetPath)
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      return
    }
    message.success('删除成功')
    deleteModalShowing.value = false
    deleteTarget.value = null
    await refresh()
  } finally {
    deleting.value = false
  }
}

function handleSearch() {
  if (viewMode.value === 'videos') {
    loadVideos()
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (!playerModalShowing.value || !activePreview.value) return
  const tag = (e.target as HTMLElement | null)?.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA') return

  const el = activePreview.value.is_video ? videoElRef.value : audioElRef.value
  if (!el) return

  if (e.code === 'Space') {
    e.preventDefault()
    if (el.paused) {
      void el.play()
    } else {
      el.pause()
    }
  } else if (e.code === 'ArrowLeft') {
    e.preventDefault()
    el.currentTime = Math.max(0, el.currentTime - 5)
  } else if (e.code === 'ArrowRight') {
    e.preventDefault()
    el.currentTime = Math.min(el.duration || el.currentTime + 5, el.currentTime + 5)
  } else if (e.code === 'KeyF' && activePreview.value.is_video && videoElRef.value) {
    e.preventDefault()
    if (document.fullscreenElement) {
      void document.exitFullscreen()
    } else {
      void videoElRef.value.requestFullscreen()
    }
  }
}

watch(playerModalShowing, (showing) => {
  if (!showing) {
    activePreview.value = null
    playbackError.value = ''
    revokeSubtitleTracks()
  }
})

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
  window.addEventListener('keydown', handleKeydown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  revokeSubtitleTracks()
})
</script>

<template>
  <div class="h-full flex flex-col overflow-hidden bg-white dark:bg-[#101014] select-text">
    <div
      class="flex flex-wrap items-center gap-2 p-2 border-b border-solid border-gray-200 dark:border-zinc-800 bg-[#FAFAFA] dark:bg-[#18181C] flex-shrink-0">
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
        class="max-w-72 truncate max-md:hidden"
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
              class="rounded-lg border border-solid overflow-hidden flex flex-col transition-shadow hover:shadow-md bg-white dark:bg-[#18181C] max-md:flex-row"
              :class="
                activePreview?.rel_path === item.rel_path
                  ? 'border-sky-500 ring-1 ring-sky-400'
                  : 'border-gray-200 dark:border-zinc-800'
              ">
              <div
                class="relative aspect-video bg-gray-100 dark:bg-zinc-800/80 flex items-center justify-center cursor-pointer overflow-hidden group max-md:w-40 max-md:shrink-0 max-md:self-start"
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
                <span
                  v-if="getCoverResolutionBadge(item)"
                  class="absolute top-1.5 left-1.5 bg-black/70 text-white text-11px leading-tight px-1.5 py-0.5 rounded font-medium">
                  {{ getCoverResolutionBadge(item) }}
                </span>
                <span
                  v-if="item.duration_sec && item.duration_sec > 0"
                  class="absolute bottom-1.5 right-1.5 bg-black/70 text-white text-11px leading-tight px-1.5 py-0.5 rounded font-mono">
                  {{ formatDuration(item.duration_sec) }}
                </span>
              </div>

              <div class="p-2.5 flex flex-col gap-1 flex-1 max-md:min-w-0 max-md:p-2">
                <div
                  class="font-bold text-sm line-clamp-2 cursor-pointer hover:text-sky-600 dark:hover:text-sky-400"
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
                    <n-button size="tiny" title="下载到本地">
                      <template #icon>
                        <n-icon><PhDownloadSimple /></n-icon>
                      </template>
                    </n-button>
                  </a>
                  <n-button size="tiny" type="error" ghost title="删除" @click="requestDeleteVideo(item)">
                    <template #icon>
                      <n-icon><PhTrash /></n-icon>
                    </template>
                  </n-button>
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
              class="flex items-center gap-2.5 p-2 rounded-lg border border-solid border-gray-200 dark:border-zinc-800 dark:bg-[#18181C] hover:border-sky-400 hover:bg-sky-50/50 dark:hover:bg-sky-500/10 cursor-pointer transition-colors group"
              @click="loadDir(dir.rel_path)">
              <div
                class="w-16 h-10 rounded overflow-hidden bg-gray-100 dark:bg-zinc-800 flex items-center justify-center flex-shrink-0">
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
              <n-button
                size="tiny"
                type="error"
                quaternary
                class="opacity-70 group-hover:opacity-100"
                title="删除文件夹"
                @click.stop="requestDeleteEntry(dir.name, dir.rel_path, true)">
                <template #icon>
                  <n-icon><PhTrash /></n-icon>
                </template>
              </n-button>
            </div>
          </div>

          <div
            v-if="filteredFiles.length > 0"
            class="border border-solid border-gray-200 dark:border-zinc-800 rounded-lg divide-y divide-gray-100 dark:divide-zinc-800">
            <div
              v-for="file in filteredFiles"
              :key="file.rel_path"
              class="flex items-center gap-2.5 px-3 py-2 hover:bg-gray-50 dark:hover:bg-white/5 max-md:flex-wrap max-md:gap-y-1">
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
              <span class="text-sm truncate flex-1 max-md:min-w-32" :title="file.name">{{ file.name }}</span>
              <n-tag v-if="file.duration_sec && file.duration_sec > 0" size="tiny" :bordered="false">
                {{ formatDuration(file.duration_sec) }}
              </n-tag>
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
              <n-button
                size="tiny"
                type="error"
                ghost
                title="删除文件"
                @click="requestDeleteEntry(file.name, file.rel_path, false)">
                <template #icon>
                  <n-icon><PhTrash /></n-icon>
                </template>
              </n-button>
            </div>
          </div>
        </template>
      </n-spin>
    </div>

    <n-modal v-model:show="playerModalShowing">
      <n-dialog v-if="activePreview" :showIcon="false" style="width: 960px; max-width: 96vw" @close="closePlayer">
        <template #header>
          <div class="flex items-center gap-2 pr-6 min-w-0">
            <span class="font-bold text-base truncate" :title="activePreview.name">{{ activePreview.name }}</span>
            <n-tag size="tiny" :bordered="false" class="flex-shrink-0">{{ formatSize(activePreview.size) }}</n-tag>
          </div>
        </template>

        <div class="flex flex-col gap-3">
          <n-alert v-if="playbackError" type="warning" closable @close="playbackError = ''">
            {{ playbackError }}
          </n-alert>

          <div class="bg-black rounded-lg overflow-hidden flex items-center justify-center">
            <video
              v-if="activePreview.is_video"
              ref="videoElRef"
              :key="activePreviewUrl"
              :src="activePreviewUrl"
              controls
              autoplay
              playsinline
              preload="metadata"
              crossorigin="anonymous"
              class="w-full max-h-[65vh]"
              @loadedmetadata="onMediaLoaded"
              @ratechange="onRateChange"
              @volumechange="onVolumeChange"
              @ended="onMediaEnded"
              @error="onMediaError">
              <track
                v-if="activeSubtitleTrack"
                kind="subtitles"
                :label="activeSubtitleTrack.label"
                :src="activeSubtitleTrack.vttUrl"
                default />
            </video>
            <div v-else-if="activePreview.is_audio" class="w-full p-6 bg-gray-900">
              <audio
                ref="audioElRef"
                :key="activePreviewUrl"
                :src="activePreviewUrl"
                controls
                autoplay
                class="w-full"
                @loadedmetadata="onMediaLoaded"
                @ratechange="onRateChange"
                @volumechange="onVolumeChange"
                @ended="onMediaEnded"
                @error="onMediaError" />
            </div>
            <img
              v-else-if="activePreview.is_image"
              :src="activePreviewUrl"
              class="max-h-[65vh] object-contain"
              alt="" />
            <n-spin v-else-if="activePreview.is_text" :show="textPreviewLoading" class="w-full">
              <pre
                class="w-full max-h-[60vh] overflow-auto bg-gray-900 text-gray-100 text-xs p-3 m-0 whitespace-pre-wrap break-all"
                >{{ textPreviewContent }}</pre
              >
            </n-spin>
          </div>

          <div v-if="playerMediaSpecs.length > 0" class="flex flex-wrap items-center gap-1.5">
            <n-tag
              v-for="spec in playerMediaSpecs"
              :key="spec.label"
              size="tiny"
              :type="spec.type ?? 'default'"
              :bordered="false">
              {{ spec.label }}
            </n-tag>
          </div>

          <div v-if="activePreview.is_video || activePreview.is_audio" class="flex flex-wrap items-center gap-2">
            <n-button size="tiny" :disabled="!hasPrev" @click="playPrev">
              <template #icon>
                <n-icon><PhSkipBack /></n-icon>
              </template>
              上一个
            </n-button>
            <n-button size="tiny" :disabled="!hasNext" @click="playNext">
              <template #icon>
                <n-icon><PhSkipForward /></n-icon>
              </template>
              下一个
            </n-button>

            <div class="flex items-center gap-1 ml-1">
              <span class="text-xs text-gray-500">倍速:</span>
              <n-button
                v-for="r in playbackRates"
                :key="r"
                size="tiny"
                :type="playbackRate === r ? 'primary' : 'default'"
                :secondary="playbackRate === r"
                @click="setPlaybackRate(r)">
                {{ r }}x
              </n-button>
            </div>

            <div class="flex items-center gap-1.5 ml-1">
              <span class="text-xs text-gray-500">自动连播</span>
              <n-switch v-model:value="autoNext" size="small" />
            </div>

            <div v-if="subtitleTracks.length > 0" class="flex items-center gap-1 ml-1">
              <n-icon size="16" class="text-gray-500"><PhSubtitles /></n-icon>
              <n-select
                v-model:value="activeSubtitlePath"
                size="tiny"
                :options="subtitleOptions"
                style="width: 170px" />
            </div>

            <span v-if="activePreview.is_video" class="text-xs text-gray-400 ml-auto max-md:hidden">
              空格暂停/播放 · ←/→ 快进退5秒 · F 全屏
            </span>
          </div>

          <div
            class="flex flex-wrap items-center gap-2 pt-1 border-t border-solid border-gray-100 dark:border-zinc-800">
            <span class="text-xs text-gray-500 dark:text-gray-400 truncate flex-1" :title="activePreview.rel_path">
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
            <n-button
              size="tiny"
              type="error"
              ghost
              @click="requestDeleteEntry(activePreview.name, activePreview.rel_path, false)">
              <template #icon>
                <n-icon><PhTrash /></n-icon>
              </template>
              删除
            </n-button>
          </div>

          <div v-if="activePreview.sibling_files.length > 1" class="flex flex-col gap-1.5">
            <div class="flex flex-wrap items-center gap-2">
              <span class="text-xs text-gray-500 dark:text-gray-400">
                同目录文件 ({{ filteredSiblingFiles.length }}/{{ activePreview.sibling_files.length }}):
              </span>
              <n-checkbox v-model:checked="siblingVideosOnly" size="small">
                <span class="text-xs text-gray-600 dark:text-gray-300">仅展示视频文件</span>
              </n-checkbox>
            </div>
            <div class="flex flex-wrap items-center gap-1.5">
              <span v-if="filteredSiblingFiles.length === 0" class="text-xs text-gray-400">当前目录无视频文件</span>
              <div
                v-for="sf in filteredSiblingFiles"
                :key="sf.rel_path"
                class="inline-flex items-center gap-1 rounded border border-solid px-1.5 py-0.5 text-xs"
                :class="
                  sf.rel_path === activePreview.rel_path
                    ? 'border-sky-400 bg-sky-50 dark:bg-sky-500/20'
                    : 'border-gray-200 dark:border-zinc-700 bg-white dark:bg-zinc-800/80'
                ">
                <span
                  class="cursor-pointer hover:text-sky-600 dark:hover:text-sky-400 max-w-44 truncate"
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
                  class="text-gray-500 dark:text-gray-400 hover:text-sky-600 dark:hover:text-sky-400 flex items-center"
                  title="下载到本地">
                  <n-icon size="14"><PhDownloadSimple /></n-icon>
                </a>
              </div>
            </div>
          </div>
        </div>
      </n-dialog>
    </n-modal>

    <n-modal v-model:show="deleteModalShowing">
      <n-dialog
        v-if="deleteTarget"
        :showIcon="false"
        title="确认删除"
        style="width: 460px; max-width: 95vw"
        @close="deleteModalShowing = false">
        <div class="flex flex-col gap-3">
          <div class="text-sm">
            确定要永久删除服务端{{ deleteTarget.is_dir ? '文件夹' : '文件' }}
            <span class="font-bold text-red-600 dark:text-red-400 break-all">「{{ deleteTarget.name }}」</span>
            吗？{{ deleteTarget.is_dir ? '文件夹内所有文件都将被删除，' : '' }}此操作不可恢复。
          </div>

          <n-checkbox v-if="!deleteTarget.is_dir && deleteTarget.dir_rel_path" v-model:checked="deleteWholeFolder">
            同时删除所在剧集目录「{{ deleteTarget.dir_rel_path }}」（含弹幕、封面、NFO 等全部文件）
          </n-checkbox>

          <div class="flex justify-end gap-2 mt-2">
            <n-button :disabled="deleting" @click="deleteModalShowing = false">取消</n-button>
            <n-button type="error" :loading="deleting" @click="confirmDelete">确认删除</n-button>
          </div>
        </div>
      </n-dialog>
    </n-modal>
  </div>
</template>
