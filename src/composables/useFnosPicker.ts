import { TrimApp } from '@trimjs/web-app'

export type FnosPickDirResult =
  | { status: 'selected'; path: string }
  | { status: 'cancelled' }
  | { status: 'error'; message: string }
  | { status: 'unavailable'; reason?: string }

const APP_NAME = 'bilibili-video-downloader'
const READY_TIMEOUT_MS = 2500

let instance: TrimApp | null = null
let activePickPromise: Promise<FnosPickDirResult> | null = null

export function getTrimApp(): TrimApp {
  if (!instance) {
    instance = new TrimApp({ appName: APP_NAME })
  }
  return instance
}

export async function waitForTrimHost(app: TrimApp = getTrimApp()): Promise<boolean> {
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

function hasWebPickerMethod(app: TrimApp, method: 'pickUserFile' | 'pickSharedFile'): boolean {
  if (!app.isWeb) {
    return true
  }
  const internal = app as unknown as {
    osConnector?: {
      methods?: Record<string, unknown>
    } | null
  }
  return typeof internal.osConnector?.methods?.[method] === 'function'
}

function extractFirstNonEmptyString(val: unknown): string | null {
  if (typeof val === 'string') {
    const trimmed = val.trim()
    return trimmed.length > 0 ? trimmed : null
  }
  if (Array.isArray(val)) {
    for (const item of val) {
      if (typeof item === 'string' && item.trim().length > 0) {
        return item.trim()
      }
    }
  }
  return null
}

function extractSelectedPath(res: unknown): string | null {
  const direct = extractFirstNonEmptyString(res)
  if (direct) {
    return direct
  }
  if (!res || typeof res !== 'object') {
    return null
  }

  const record = res as Record<string, unknown>
  if (typeof record.code === 'number' && record.code !== 0) {
    return null
  }
  if (typeof record.result === 'string' && record.result !== 'succ') {
    return null
  }

  return (
    extractFirstNonEmptyString(record.data) ??
    extractFirstNonEmptyString(record.paths) ??
    extractFirstNonEmptyString(record.path)
  )
}

function isCancelMessage(text: unknown): boolean {
  return typeof text === 'string' && /cancel|取消|abort|closed?|dismiss/i.test(text)
}

function isCancelResponse(res: unknown): boolean {
  if (res === undefined || res === null) {
    return true
  }
  if (typeof res === 'string') {
    return res.trim().length === 0 || isCancelMessage(res)
  }
  if (Array.isArray(res)) {
    return res.length === 0
  }
  if (typeof res === 'object') {
    const record = res as Record<string, unknown>
    if (record.code === -1 || record.result === 'cancel' || record.status === 'cancel') {
      return true
    }
    if (record.code === 0 && Array.isArray(record.data) && record.data.length === 0) {
      return true
    }
    if (isCancelMessage(record.msg) || isCancelMessage(record.errmsg) || isCancelMessage(record.message)) {
      return true
    }
  }
  return false
}

function extractErrorMessage(res: unknown): string {
  if (res && typeof res === 'object') {
    const record = res as Record<string, unknown>
    if (record.code === 200003) {
      return '飞牛文件选择接口权限未就绪，请检查应用文件访问权限'
    }
    for (const key of ['msg', 'errmsg', 'message']) {
      const val = record[key]
      if (typeof val === 'string' && val.trim().length > 0) {
        return val.trim()
      }
    }
  }
  return '所选目录未能完成飞牛系统授权'
}

async function runPickFnosDownloadDir(): Promise<FnosPickDirResult> {
  const app = getTrimApp()
  const available = await waitForTrimHost(app)
  if (!available) {
    return { status: 'unavailable' }
  }

  // 在调起任何原生弹窗之前检查宿主方法是否存在；一旦调用了原生选择器，绝不再串联调用第二个选择器或弹出自建弹窗
  if (!hasWebPickerMethod(app, 'pickUserFile')) {
    return { status: 'unavailable', reason: '当前飞牛系统版本暂不支持目录授权选择器' }
  }

  try {
    const res = await app.pickUserFile({
      directory: true,
      multiple: false,
      creatable: true,
      title: '选择下载目录',
      okText: '选择此目录',
    })

    const selected = extractSelectedPath(res)
    if (selected) {
      return { status: 'selected', path: selected }
    }
    if (isCancelResponse(res)) {
      return { status: 'cancelled' }
    }
    return { status: 'error', message: extractErrorMessage(res) }
  } catch (err) {
    if (isCancelResponse(err) || (err instanceof Error && isCancelMessage(err.message))) {
      return { status: 'cancelled' }
    }
    if (!app.isWeb && err instanceof Error && /requires appApi|not a function|NotSupported/i.test(err.message)) {
      return { status: 'unavailable', reason: '当前飞牛 App 版本暂不支持目录授权选择器' }
    }
    return {
      status: 'error',
      message: err instanceof Error && err.message ? err.message : '调用飞牛文件选择器失败',
    }
  }
}

/**
 * 调用飞牛 fnOS 系统文件选择器选择下载目录。
 * - 仅在非飞牛宿主环境或宿主不存在该接口（尚未弹出任何原生窗口）时返回 `unavailable`，由调用方回退至内置目录浏览器。
 * - 一旦已调起飞牛原生选择器，取消或报错均不会再次调起 `pickFile` 或弹出内置目录浏览器。
 */
export function pickFnosDownloadDir(): Promise<FnosPickDirResult> {
  if (activePickPromise) {
    return activePickPromise
  }
  activePickPromise = runPickFnosDownloadDir().finally(() => {
    activePickPromise = null
  })
  return activePickPromise
}
