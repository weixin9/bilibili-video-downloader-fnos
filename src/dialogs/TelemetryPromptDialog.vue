<script setup lang="ts">
import { computed } from 'vue'
import { NButton, NDialog, NModal } from 'naive-ui'
import { useStore } from '../store.ts'

const store = useStore()

const showing = computed<boolean>({
  get: () => store.config !== undefined && !store.config.telemetry_prompted,
  set: (val) => {
    if (!val && store.config !== undefined && !store.config.telemetry_prompted) {
      choose(false)
    }
  },
})

function choose(enabled: boolean) {
  if (store.config === undefined) {
    return
  }
  store.config.telemetry_enabled = enabled
  store.config.telemetry_prompted = true
}
</script>

<template>
  <n-modal v-model:show="showing" :mask-closable="false">
    <n-dialog :showIcon="false" title="用户体验改进计划" style="width: 460px; max-width: 92vw" @close="choose(false)">
      <div class="flex flex-col gap-3 text-sm leading-relaxed text-gray-700 dark:text-gray-200">
        <p class="m-0">
          为了帮助我们更快定位并修复问题，是否愿意开启「用户体验改进计划」？开启后，应用会定时将脱敏后的
          <strong>ERROR 级别错误日志</strong>
          上报至
          <code class="text-xs bg-gray-100 dark:bg-white/10 px-1 py-0.5 rounded">fnbilibili.hwxbox.cn</code>
          。
        </p>
        <div
          class="bg-gray-100 dark:bg-white/6 rounded-lg p-3 text-xs text-gray-600 dark:text-gray-300 flex flex-col gap-1">
          <div>• 上报内容：错误日志、应用版本、系统与架构、随机生成的匿名实例 ID</div>
          <div>• 不会上报：SESSDATA、Cookie、账号信息、授权令牌（发送前自动脱敏）</div>
          <div>• 你随时可以在「设置 → 下载内容 → 其他」中开启或关闭此选项</div>
        </div>
        <div class="flex justify-end gap-2 mt-1">
          <n-button @click="choose(false)">暂不开启</n-button>
          <n-button type="primary" @click="choose(true)">开启并参与</n-button>
        </div>
      </div>
    </n-dialog>
  </n-modal>
</template>
