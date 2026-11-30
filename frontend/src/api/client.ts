import axios, { type AxiosInstance, type AxiosError } from 'axios'
import type { ApiError } from '@/types/domain'

declare module 'axios' {
  interface InternalAxiosRequestConfig {
    _retry?: boolean
  }
}

const API_TIMEOUT_MS = Number(import.meta.env.VITE_API_TIMEOUT_MS) || 5_000

export const api: AxiosInstance = axios.create({
  baseURL: '/api/v1',
  withCredentials: true,
  headers: { 'Content-Type': 'application/json' },
  timeout: API_TIMEOUT_MS,
})

let isRefreshing = false
let refreshQueue: Array<(ok: boolean) => void> = []

function notifyQueue(ok: boolean) {
  refreshQueue.forEach(resolve => resolve(ok))
  refreshQueue = []
}

export async function tryRefreshSession(): Promise<boolean> {
  if (isRefreshing) {
    return new Promise<boolean>(resolve => refreshQueue.push(resolve))
  }

  isRefreshing = true
  try {
    await api.post('/auth/refresh')
    notifyQueue(true)
    return true
  } catch {
    try {
      await api.get('/auth/me')
      notifyQueue(true)
      return true
    } catch {
      notifyQueue(false)
      return false
    }
  } finally {
    isRefreshing = false
  }
}

function isAuthProbe(url: string | undefined, method: string | undefined): boolean {
  const u = url ?? ''
  const m = (method ?? '').toUpperCase()
  return (u === '/auth/me' && m === 'GET') || u === '/auth/refresh'
}

api.interceptors.response.use(
  response => response,
  async (error: AxiosError<ApiError>) => {
    const original = error.config
    if (!original) return Promise.reject(error)

    const status = error.response?.status

    const shouldRefresh = status === 401 && !original._retry

    if (shouldRefresh) {
      if (isAuthProbe(original.url, original.method)) {
        return Promise.reject(error)
      }

      const ok = await tryRefreshSession()
      if (!ok) {
        window.dispatchEvent(new CustomEvent('laruche:session-expired'))
        return Promise.reject(error)
      }

      original._retry = true
      return api.request(original)
    }

    return Promise.reject(error)
  }
)

export function extractApiError(error: unknown): string {
  if (axios.isAxiosError(error)) {
    const data = error.response?.data as ApiError | undefined
    if (data?.message?.startsWith('errors.')) return data.message
    if (data?.error) return `errors.${data.error}`
  }
  return 'errors.unknown'
}
