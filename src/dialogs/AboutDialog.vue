<script setup lang="ts">
import { commands, ServerInfo } from '../bindings.ts'
import { ref, onMounted } from 'vue'
import icon from '../assets/app-icon.png'
import { NA, NDialog, NModal } from 'naive-ui'

const showing = defineModel<boolean>('showing', { required: true })
const serverInfo = ref<ServerInfo>()

onMounted(async () => {
  serverInfo.value = await commands.getServerInfo()
})
</script>

<template>
  <n-modal v-model:show="showing">
    <n-dialog :showIcon="false" @close="showing = false">
      <div class="flex flex-col items-center gap-row-6">
        <img :src="icon" alt="icon" class="w-32 h-32" />
        <div class="text-center text-gray-400 text-xs">
          <div>
            如果本项目对你有帮助，欢迎来
            <n-a href="https://github.com/weixin9/bilibili-video-downloader-fnos" target="_blank">GitHub</n-a>
            点个Star⭐支持！
          </div>
          <div class="mt-1">你的支持是我持续更新维护的动力🙏</div>
        </div>
        <div class="flex flex-col w-full gap-row-3 px-6">
          <div class="flex items-center justify-between py-2 px-4 bg-gray-100 rounded-lg">
            <span class="text-gray-500">软件版本</span>
            <div class="font-medium">v{{ serverInfo?.version ?? '1.0.0' }} (NAS WebUI)</div>
          </div>
          <div v-if="serverInfo" class="flex items-center justify-between py-2 px-4 bg-gray-100 rounded-lg">
            <span class="text-gray-500">运行环境</span>
            <div class="font-medium">{{ serverInfo.os }} / {{ serverInfo.arch }}</div>
          </div>
          <div class="flex items-center justify-between py-2 px-4 bg-gray-100 rounded-lg">
            <span class="text-gray-500">开源地址</span>
            <n-a href="https://github.com/weixin9/bilibili-video-downloader-fnos" target="_blank">GitHub</n-a>
          </div>
          <div class="flex items-center justify-between py-2 px-4 bg-gray-100 rounded-lg gap-2">
            <span class="text-gray-500 shrink-0">原项目</span>
            <n-a
              href="https://github.com/lanyeeee/bilibili-video-downloader"
              target="_blank"
              class="truncate text-right">
              lanyeeee/bilibili-video-downloader
            </n-a>
          </div>
          <div class="flex items-center justify-between py-2 px-4 bg-gray-100 rounded-lg">
            <span class="text-gray-500">问题反馈</span>
            <n-a href="https://github.com/weixin9/bilibili-video-downloader-fnos/issues" target="_blank">
              GitHub Issues
            </n-a>
          </div>
        </div>
        <div class="flex flex-col text-xs items-center text-gray-400">
          <div>
            Copyright © 2025-2026
            <n-a href="https://github.com/lanyeeee" target="_blank">lanyeeee</n-a>
          </div>
          <div>
            Released under
            <n-a href="https://github.com/weixin9/bilibili-video-downloader-fnos/blob/main/LICENSE" target="_blank">
              MIT License
            </n-a>
          </div>
        </div>
      </div>
    </n-dialog>
  </n-modal>
</template>
