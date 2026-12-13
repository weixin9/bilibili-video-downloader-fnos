<script setup lang="ts">
import { ref } from 'vue'
import { PhFolderOpen } from '@phosphor-icons/vue'
import { useStore } from '../../../store.ts'
import { NButton, NIcon, NInput, NInputGroup, NInputGroupLabel, useMessage } from 'naive-ui'
import ServerDirPickerModal from '../../../components/ServerDirPickerModal.vue'

const store = useStore()
const message = useMessage()
const pickerShowing = ref(false)

function selectDownloadDir() {
  if (store.config === undefined) {
    return
  }
  pickerShowing.value = true
}

function handleDirSelected(dir: string) {
  if (store.config === undefined) {
    return
  }
  store.config.download_dir = dir
}

async function copyDownloadDir() {
  if (store.config === undefined) {
    return
  }
  try {
    await navigator.clipboard.writeText(store.config.download_dir)
    message.success('已复制服务端下载路径')
  } catch {
    pickerShowing.value = true
  }
}
</script>

<template>
  <n-input-group class="box-border" v-if="store.config !== undefined">
    <n-input-group-label size="small">下载目录</n-input-group-label>
    <n-input
      v-model:value="store.config.download_dir"
      size="small"
      readonly
      class="cursor-pointer"
      @click="selectDownloadDir" />
    <n-button size="small" @click="selectDownloadDir">浏览</n-button>
    <n-button class="w-10" size="small" title="复制服务端路径" @click="copyDownloadDir">
      <template #icon>
        <n-icon size="20">
          <PhFolderOpen />
        </n-icon>
      </template>
    </n-button>
    <ServerDirPickerModal
      v-model:showing="pickerShowing"
      :initial-path="store.config.download_dir"
      @select="handleDirSelected" />
  </n-input-group>
</template>
