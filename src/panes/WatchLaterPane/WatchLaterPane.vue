<script setup lang="ts">
import { ref, watch } from 'vue'
import { useStore } from '../../store.ts'
import { commands, WatchLaterInfo } from '../../bindings.ts'
import WatchLaterPanel from './components/WatchLaterPanel.vue'
import { NButton, NEmpty, NSpin } from 'naive-ui'

const store = useStore()

const watchLaterInfo = ref<WatchLaterInfo>()
const loading = ref(false)
const loadError = ref('')

async function fetchWatchLater() {
  if (store.userInfo === undefined) {
    watchLaterInfo.value = undefined
    loadError.value = ''
    return
  }
  loading.value = true
  loadError.value = ''
  try {
    const result = await commands.getWatchLaterInfo(1)
    if (result.status === 'error') {
      console.error(result.error)
      loadError.value = result.error.message || result.error.err_title
      return
    }
    watchLaterInfo.value = result.data
  } finally {
    loading.value = false
  }
}

watch(
  () => store.userInfo,
  async () => {
    await fetchWatchLater()
  },
  { immediate: true },
)

watch(
  () => store.currentNavName,
  async (nav) => {
    if (nav === 'watch_later' && store.userInfo !== undefined && watchLaterInfo.value === undefined && !loading.value) {
      await fetchWatchLater()
    }
  },
)
</script>

<template>
  <div v-if="watchLaterInfo !== undefined" class="h-full">
    <WatchLaterPanel v-model:watch-later-info="watchLaterInfo" />
  </div>
  <div v-else-if="store.userInfo !== undefined" class="h-full flex items-center justify-center">
    <n-spin v-if="loading" description="正在加载稍后再看..." />
    <n-empty v-else :description="loadError ? `加载失败: ${loadError}` : '暂未获取到稍后再看数据'">
      <template #extra>
        <n-button size="small" type="primary" @click="fetchWatchLater">重新加载</n-button>
      </template>
    </n-empty>
  </div>
  <n-empty v-else class="mt-2" description="请先登录" />
</template>
