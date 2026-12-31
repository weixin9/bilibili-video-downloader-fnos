import { TrimApp } from '@trimjs/web-app'

export type FnosPickDirResult =
  | { status: 'selected'; path: string }
  | { status: 'cancelled' }
  | { status: 'unavailable'; reason?: string }

const APP_NAME = 'bilibili-video-downloader'
const READY_TIMEOUT_MS = 2500
const SIDEBAR_GROUPS = ['myFiles', 'otherShare', 'external', 'team', 'storage']

let instance: TrimApp | null = null

function getTrimApp(): TrimApp {
  if (!instance) {
    instance = new TrimApp({ appName: APP_NAME })
  }
  return instance
}

async function waitForReady(app: TrimApp): Promise<boolean> {
  try {
    await Promise.race([
      app.ready(),
      new Promise<never>((_, reject) => {
        setTimeout(() => reject(new Error('timeout')), READY_TIMEOUT_MS)
      }),
    ])
    return !app.isStandaloneWeb
  } catch {
    return false
  }
}

/**
 * 调用飞牛 fnOS 系统文件选择器选择下载目录。
 * 不在飞牛宿主环境或宿主不支持时返回 `unavailable`，由调用方回退至自建目录浏览器。
 */
export async function pickFnosDownloadDir(): Promise<FnosPickDirResult> {
  const app = getTrimApp()
  const available = await waitForReady(app)
  if (!available) {
    return { status: 'unavailable', reason: '当前环境未检测到飞牛系统宿主' }
  }

  const pickerParams = {
    directory: true,
    multiple: false,
    creatable: true,
    sidebarGroup: SIDEBAR_GROUPS,
    title: '选择下载目录',
    okText: '选择此目录',
  }

  try {
    const res = await app.pickUserFile(pickerParams)
    if (!res) {
      return { status: 'cancelled' }
    }
    if (res.code === 0 && Array.isArray(res.data)) {
      const selected = res.data[0]?.trim()
      return selected ? { status: 'selected', path: selected } : { status: 'cancelled' }
    }
    // 用户取消通常返回非 0 状态码（如 cancel），但权限不足时应提示并允许回退自建浏览
    if (res.msg && /cancel|取消/i.test(res.msg)) {
      return { status: 'cancelled' }
    }
    if (res.code === 200003) {
      return { status: 'unavailable', reason: '飞牛文件选择接口权限未就绪，已切换至内置目录浏览器' }
    }
  } catch {
    // 若旧版本宿主不支持 pickUserFile，继续尝试 pickFile
  }

  try {
    const files = await app.pickFile(pickerParams)
    const selected = files?.[0]?.trim()
    return selected ? { status: 'selected', path: selected } : { status: 'cancelled' }
  } catch (err) {
    return {
      status: 'unavailable',
      reason: err instanceof Error ? err.message : '飞牛文件选择接口暂不可用',
    }
  }
}
