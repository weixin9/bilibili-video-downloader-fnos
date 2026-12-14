<script setup lang="ts">
import icon from '../assets/app-icon.png'
import { ref } from 'vue'
import { NTag } from 'naive-ui'
import { useStore } from '../store.ts'
import { ensureHttps } from '../utils.tsx'
import LoginDialog from '../dialogs/LoginDialog.vue'

const store = useStore()

const loginDialogShowing = ref<boolean>(false)
</script>

<template>
  <div class="flex items-center bg-[#F2F2F2] border-b-solid border-b-1 border-b-[#DADADA] h-10 px-2 flex-shrink-0">
    <img :src="icon" alt="icon" class="mr-2 w-6 h-6 shrink-0" draggable="false" />
    <span class="text-base font-medium select-none truncate min-w-0">哔哩哔哩视频下载器</span>
    <n-tag class="ml-2 max-md:hidden" size="small" type="info" :bordered="false">WebUI</n-tag>

    <div
      class="flex whitespace-nowrap ml-auto mr-2 shrink-0 max-md:mr-0 max-md:pl-2"
      @click="loginDialogShowing = true">
      <div v-if="store.userInfo !== undefined" class="flex items-center gap-2 whitespace-nowrap cursor-pointer">
        <img
          class="w-8 h-8 rounded-full"
          :src="`${ensureHttps(store.userInfo.face)}@128w_128h`"
          alt=""
          draggable="false" />
        <div class="line-clamp-1 max-md:max-w-20">{{ store.userInfo.uname }}</div>
      </div>
      <div v-else class="flex items-center gap-2 whitespace-nowrap cursor-pointer" @click="loginDialogShowing = true">
        <img
          class="w-8 h-8 rounded-full"
          src="https://i0.hdslb.com/bfs/face/member/noface.jpg@128w_128h"
          alt=""
          draggable="false" />
        <div class="line-clamp-1 max-md:max-w-20">未登录</div>
      </div>
    </div>

    <LoginDialog v-model:showing="loginDialogShowing" />
  </div>
</template>
