<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands, EpisodeFileInfo, getEpisodeFileUrl } from '../../../bindings.ts'
import { PhCopy, PhDownloadSimple, PhPlay } from '@phosphor-icons/vue'
import { NAlert, NButton, NDialog, NEmpty, NIcon, NModal, NSpin, NTag, useMessage } from 'naive-ui'

const showing = defineModel<boolean>('showing', { required: true })
const props = defineProps<{
  episodeDir: string
  title: string
  autoPlayFirstVideo?: boolean
}>()

const message = useMessage()
const loading = ref(false)
const files = ref<EpisodeFileInfo[]>([])
const previewFile = ref<EpisodeFileInfo | null>(null)
const playbackError = ref('')

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`
}

const previewUrl = computed(() => {
  if (!previewFile.value) return ''
  return getEpisodeFileUrl(props.episodeDir, previewFile.value.name, false)
})

async function loadFiles() {
  loading.value = true
  previewFile.value = null
  try {
    const res = await commands.listEpisodeFiles(props.episodeDir)
    if (res.status === 'error') {
      message.error(res.error.message || res.error.err_title)
      files.value = []
      return
    }
    files.value = res.data
    if (props.autoPlayFirstVideo) {
      const merged = files.value.find((f) => f.is_video && f.name.includes('-merged'))
      const firstVideo = merged ?? files.value.find((f) => f.is_video)
      if (firstVideo) {
        previewFile.value = firstVideo
      }
    }
  } finally {
    loading.value = false
  }
}

watch(showing, (val) => {
  playbackError.value = ''
  if (val) {
    loadFiles()
  } else {
    previewFile.value = null
  }
})

watch(previewFile, () => {
  playbackError.value = ''
})

async function copyDirPath() {
  try {
    await navigator.clipboard.writeText(props.episodeDir)
    message.success('已复制服务端目录路径')
  } catch {
    message.info(props.episodeDir)
  }
}
</script>

<template>
  <n-modal v-model:show="showing">
    <n-dialog
      :showIcon="false"
      :title="title || '已下载文件'"
      style="width: 760px; max-width: 95vw"
      @close="showing = false">
      <div class="flex flex-col gap-3">
        <div
          class="flex items-center gap-2 text-xs text-gray-500 dark:text-gray-400 bg-gray-100 dark:bg-white/6 rounded px-2.5 py-1.5">
          <span class="truncate flex-1" :title="episodeDir">服务端路径：{{ episodeDir }}</span>
          <n-button size="tiny" quaternary @click="copyDirPath">
            <template #icon>
              <n-icon><PhCopy /></n-icon>
            </template>
            复制路径
          </n-button>
        </div>

        <n-alert v-if="playbackError" type="warning" closable @close="playbackError = ''">
          {{ playbackError }}
        </n-alert>

        <div v-if="previewFile" class="bg-black rounded overflow-hidden">
          <video
            v-if="previewFile.is_video"
            :key="previewUrl"
            :src="previewUrl"
            controls
            autoplay
            playsinline
            preload="metadata"
            class="w-full max-h-96"
            @error="
              playbackError = '浏览器无法解码当前视频（可能为 HEVC / AV1 编码），可点击右侧「下载」到本地播放器观看。'
            " />
          <div v-else-if="previewFile.is_audio" class="p-4 bg-gray-900">
            <div class="text-white text-xs mb-2">{{ previewFile.name }}</div>
            <audio
              :key="previewUrl"
              :src="previewUrl"
              controls
              autoplay
              class="w-full"
              @error="playbackError = '浏览器无法解码当前音频，可点击右侧「下载」到本地播放。'" />
          </div>
          <img v-else-if="previewFile.is_image" :src="previewUrl" class="max-h-96 mx-auto block" />
        </div>

        <n-spin :show="loading">
          <div
            class="border border-solid border-gray-200 dark:border-zinc-700 rounded max-h-64 overflow-auto divide-y divide-gray-100 dark:divide-zinc-800">
            <n-empty v-if="files.length === 0" description="暂无文件" class="py-8" />
            <div v-for="file in files" :key="file.name" class="flex items-center gap-2 px-3 py-2 text-sm">
              <span class="truncate flex-1" :title="file.name">{{ file.name }}</span>
              <n-tag size="tiny" :bordered="false">{{ formatSize(file.size) }}</n-tag>
              <n-button
                v-if="file.is_video || file.is_audio || file.is_image"
                size="tiny"
                secondary
                type="primary"
                @click="previewFile = file">
                <template #icon>
                  <n-icon><PhPlay /></n-icon>
                </template>
                预览
              </n-button>
              <a :href="getEpisodeFileUrl(episodeDir, file.name, true)" :download="file.name" class="no-underline">
                <n-button size="tiny">
                  <template #icon>
                    <n-icon><PhDownloadSimple /></n-icon>
                  </template>
                  下载
                </n-button>
              </a>
            </div>
          </div>
        </n-spin>
      </div>
    </n-dialog>
  </n-modal>
</template>
