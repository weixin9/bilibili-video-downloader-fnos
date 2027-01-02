<script setup lang="ts">
import { ref } from 'vue'
import { PhCopy, PhFolderOpen } from '@phosphor-icons/vue'
import { useStore } from '../../../store.ts'
import { NButton, NIcon, NInput, NInputGroup, NInputGroupLabel, useMessage } from 'naive-ui'
import ServerDirPickerModal from '../../../components/ServerDirPickerModal.vue'
import { pickFnosDownloadDir } from '../../../composables/useFnosPicker.ts'

const store = useStore()
const message = useMessage()
const pickerShowing = ref(false)
const fnosPicking = ref(false)

function openBuiltinPicker() {
  if (store.config === undefined || fnosPicking.value) {
    return
  }
  pickerShowing.value = true
}

async function selectDownloadDirWithFnos() {
  if (store.config === undefined || fnosPicking.value) {
    return
  }
  fnosPicking.value = true
  try {
    const result = await pickFnosDownloadDir()
    if (result.status === 'selected') {
      store.config.download_dir = result.path
      message.success('已选择下载目录')
      return
    }
    if (result.status === 'cancelled') {
      return
    }
    if (result.status === 'error') {
      message.warning(`${result.message}（也可点击右侧文件夹图标使用内置目录浏览器）`)
      return
    }
    // 仅在当前未处于飞牛宿主或宿主未提供接口（未打开任何原生弹窗）时回退至内置目录浏览器
    if (result.reason) {
      message.info(`${result.reason}，已打开内置目录浏览器`)
    }
    pickerShowing.value = true
  } finally {
    fnosPicking.value = false
  }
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
  <template v-if="store.config !== undefined">
    <n-input-group class="box-border">
      <n-input-group-label size="small">下载目录</n-input-group-label>
      <n-input
        v-model:value="store.config.download_dir"
        size="small"
        readonly
        class="cursor-pointer"
        @click="openBuiltinPicker" />
      <n-button
        size="small"
        :loading="fnosPicking"
        title="优先调用飞牛系统文件选择器"
        @click.stop="selectDownloadDirWithFnos">
        浏览
      </n-button>
      <n-button size="small" title="使用内置服务端目录浏览器" @click.stop="openBuiltinPicker">
        <template #icon>
          <n-icon size="18">
            <PhFolderOpen />
          </n-icon>
        </template>
      </n-button>
      <n-button class="w-9" size="small" title="复制服务端路径" @click.stop="copyDownloadDir">
        <template #icon>
          <n-icon size="18">
            <PhCopy />
          </n-icon>
        </template>
      </n-button>
    </n-input-group>
    <ServerDirPickerModal
      v-model:showing="pickerShowing"
      :initial-path="store.config.download_dir"
      @select="handleDirSelected" />
  </template>
</template>
