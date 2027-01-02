<script setup lang="ts">
import { ref, watch } from 'vue'
import { commands, ServerDirListing } from '../bindings.ts'
import { PhArrowUp, PhFolder, PhFolderPlus } from '@phosphor-icons/vue'
import { NButton, NDialog, NEmpty, NIcon, NInput, NInputGroup, NModal, NSpin, NTag, useMessage } from 'naive-ui'

const showing = defineModel<boolean>('showing', { required: true })
const props = defineProps<{
  initialPath?: string
}>()
const emit = defineEmits<{
  select: [path: string]
}>()

const message = useMessage()
const loading = ref(false)
const listing = ref<ServerDirListing>()
const manualPath = ref('')
const newDirName = ref('')
const creatingDir = ref(false)

async function loadDir(path: string | null) {
  loading.value = true
  try {
    const result = await commands.listServerDirs(path)
    if (result.status === 'error') {
      message.error(result.error.message || result.error.err_title)
      return
    }
    listing.value = result.data
    manualPath.value = result.data.current_path
  } finally {
    loading.value = false
  }
}

watch(showing, (val) => {
  if (val) {
    loadDir(props.initialPath || null)
  }
})

async function handleCreateDir() {
  if (!listing.value || !newDirName.value.trim()) {
    return
  }
  creatingDir.value = true
  try {
    const result = await commands.createServerDir(listing.value.current_path, newDirName.value.trim())
    if (result.status === 'error') {
      message.error(result.error.message || result.error.err_title)
      return
    }
    newDirName.value = ''
    message.success('创建目录成功')
    await loadDir(result.data)
  } finally {
    creatingDir.value = false
  }
}

function handleConfirm() {
  const chosen = manualPath.value.trim() || listing.value?.current_path
  if (!chosen) {
    return
  }
  emit('select', chosen)
  showing.value = false
}
</script>

<template>
  <n-modal v-model:show="showing">
    <n-dialog
      :showIcon="false"
      title="选择服务端下载目录"
      style="width: 640px; max-width: 95vw"
      @close="showing = false">
      <div class="flex flex-col gap-3">
        <div v-if="listing && listing.shortcuts.length > 0" class="flex flex-wrap gap-1.5">
          <n-tag
            v-for="s in listing.shortcuts"
            :key="s.path"
            size="small"
            class="cursor-pointer hover:opacity-80"
            type="info"
            @click="loadDir(s.path)">
            {{ s.name }}
          </n-tag>
        </div>

        <n-input-group>
          <n-button :disabled="!listing?.parent_path || loading" @click="loadDir(listing?.parent_path ?? null)">
            <template #icon>
              <n-icon><PhArrowUp /></n-icon>
            </template>
            上级
          </n-button>
          <n-input v-model:value="manualPath" placeholder="输入或选择服务端路径" @keyup.enter="loadDir(manualPath)" />
          <n-button :loading="loading" @click="loadDir(manualPath)">跳转</n-button>
        </n-input-group>

        <n-spin :show="loading">
          <div class="border border-solid border-gray-200 dark:border-zinc-700 rounded max-h-60 overflow-auto p-1">
            <n-empty v-if="!listing || listing.entries.length === 0" description="此目录下没有子文件夹" class="py-6" />
            <div
              v-for="entry in listing?.entries ?? []"
              :key="entry.path"
              class="flex items-center gap-2 px-2 py-1.5 rounded cursor-pointer hover:bg-sky-50 dark:hover:bg-sky-500/15"
              @click="loadDir(entry.path)">
              <n-icon size="18" class="text-sky-500"><PhFolder weight="fill" /></n-icon>
              <span class="truncate text-sm">{{ entry.name }}</span>
              <n-tag v-if="!entry.writable" size="tiny" type="warning" class="ml-auto">只读</n-tag>
            </div>
          </div>
        </n-spin>

        <n-input-group>
          <n-input
            v-model:value="newDirName"
            size="small"
            placeholder="在当前目录下新建子文件夹..."
            @keyup.enter="handleCreateDir" />
          <n-button size="small" :loading="creatingDir" :disabled="!newDirName.trim()" @click="handleCreateDir">
            <template #icon>
              <n-icon><PhFolderPlus /></n-icon>
            </template>
            新建文件夹
          </n-button>
        </n-input-group>

        <div class="flex justify-end gap-2 mt-1">
          <n-button @click="showing = false">取消</n-button>
          <n-button type="primary" @click="handleConfirm">选择当前路径</n-button>
        </div>
      </div>
    </n-dialog>
  </n-modal>
</template>
