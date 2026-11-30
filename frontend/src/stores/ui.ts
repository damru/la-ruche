import { defineStore } from 'pinia'
import { usePreferredDark } from '@vueuse/core'
import { ref, computed, watch } from 'vue'
import { notificationPreferencesApi, runtimeApi } from '@/api'

type ThemePreference = 'light' | 'dark' | 'auto'

const THEME_STORAGE_KEY = 'laruche-theme'

const NOTIF_STORAGE_KEY = 'laruche-notif-prefs'
const NOTIF_MIGRATED_KEY = 'laruche-notif-prefs-migrated'

export interface NotifEvent {
  id: string

  mandatory: boolean

  default: boolean
}

export const NOTIF_EVENTS: NotifEvent[] = [
  { id: 'ag_convocation', mandatory: true, default: true },
  { id: 'levy_call_issued', mandatory: true, default: true },
  { id: 'account_security', mandatory: true, default: true },
  { id: 'ag_minutes', mandatory: false, default: true },
  { id: 'ag_vote_reminder', mandatory: false, default: true },
  { id: 'levy_overdue', mandatory: false, default: true },
  { id: 'consultation_opened', mandatory: false, default: true },
  { id: 'report_published', mandatory: false, default: true },
  { id: 'document_published', mandatory: false, default: true },
  { id: 'contract_expiring', mandatory: false, default: true },
  { id: 'claim_created', mandatory: false, default: true },
  { id: 'claim_resolved', mandatory: false, default: false },
  { id: 'task_assigned', mandatory: false, default: true },
  { id: 'task_due', mandatory: false, default: true },
  { id: 'maintenance_due', mandatory: false, default: true },
  { id: 'weekly_digest', mandatory: false, default: false },
]

function defaultNotifPrefs(): Record<string, boolean> {
  return Object.fromEntries(NOTIF_EVENTS.map((e) => [e.id, e.mandatory ? true : e.default]))
}

function readNotifPrefs(): Record<string, boolean> {
  const base = defaultNotifPrefs()
  if (typeof window === 'undefined') {
    return base
  }
  try {
    const raw = localStorage.getItem(NOTIF_STORAGE_KEY)
    if (raw) {
      const saved = JSON.parse(raw) as Record<string, boolean>
      for (const event of NOTIF_EVENTS) {
        if (!event.mandatory && typeof saved[event.id] === 'boolean') {
          base[event.id] = saved[event.id]
        }
      }
    }
  } catch {
  }
  return base
}

function persistNotifPrefs(prefs: Record<string, boolean>) {
  if (typeof window === 'undefined') {
    return
  }
  localStorage.setItem(NOTIF_STORAGE_KEY, JSON.stringify(prefs))
}

const AUTO_CLOSE_DELAY_STORAGE_KEY = 'laruche-auto-close-delay'
export const AUTO_CLOSE_DELAY_DEFAULT_SEC = 3
export const AUTO_CLOSE_DELAY_MIN_SEC = 0
export const AUTO_CLOSE_DELAY_MAX_SEC = 10

function readAutoCloseDelay(): number {
  if (typeof window === 'undefined') return AUTO_CLOSE_DELAY_DEFAULT_SEC
  const stored = localStorage.getItem(AUTO_CLOSE_DELAY_STORAGE_KEY)
  if (stored === null) return AUTO_CLOSE_DELAY_DEFAULT_SEC
  const raw = Number(stored)
  if (!Number.isInteger(raw) || raw < AUTO_CLOSE_DELAY_MIN_SEC || raw > AUTO_CLOSE_DELAY_MAX_SEC) {
    return AUTO_CLOSE_DELAY_DEFAULT_SEC
  }
  return raw
}

function persistAutoCloseDelay(seconds: number) {
  if (typeof window === 'undefined') return
  if (seconds === AUTO_CLOSE_DELAY_DEFAULT_SEC) {
    localStorage.removeItem(AUTO_CLOSE_DELAY_STORAGE_KEY)
  } else {
    localStorage.setItem(AUTO_CLOSE_DELAY_STORAGE_KEY, String(seconds))
  }
}

function readThemePreference(): ThemePreference {
  if (typeof window === 'undefined') {
    return 'auto'
  }

  const saved = localStorage.getItem(THEME_STORAGE_KEY)
  return saved === 'light' || saved === 'dark' ? saved : 'auto'
}

function persistThemePreference(preference: ThemePreference) {
  if (typeof window === 'undefined') {
    return
  }

  if (preference === 'auto') {
    localStorage.removeItem(THEME_STORAGE_KEY)
  } else {
    localStorage.setItem(THEME_STORAGE_KEY, preference)
  }
}

export const useUiStore = defineStore('ui', () => {
  const prefersDark = usePreferredDark()

  const themePreference = ref<ThemePreference>(readThemePreference())

  const theme = computed<'light' | 'dark'>(() =>
    themePreference.value === 'auto'
      ? (prefersDark.value ? 'dark' : 'light')
      : themePreference.value
  )

  const isDark = computed(() => theme.value === 'dark')

  const demoMode = ref(false)
  const runtimeLoaded = ref(false)

  watch(theme, (resolvedTheme) => {
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-theme', resolvedTheme)
    }
  }, { immediate: true })

  function setThemePreference(preference: ThemePreference) {
    themePreference.value = preference
    persistThemePreference(preference)
  }

  const notifPrefs = ref<Record<string, boolean>>(readNotifPrefs())
  const notifPrefsLoaded = ref(false)

  function applyNotifPrefs(events: { key: string; enabled: boolean }[]) {
    const next = defaultNotifPrefs()
    for (const event of events) {
      const known = NOTIF_EVENTS.find((e) => e.id === event.key)
      if (known && !known.mandatory) {
        next[event.key] = event.enabled
      }
    }
    notifPrefs.value = next
    persistNotifPrefs(next)
  }

  /**
   * Hydrates notification preferences from the server.
   * On success, also refreshes the localStorage cache. One-shot migration:
   * local values differing from server defaults are pushed to the server
   * when no server override exists yet. On network error, falls back to the
   * localStorage cache without breaking the UI.
   */
  async function loadNotifPrefs() {
    if (notifPrefsLoaded.value) {
      return
    }
    notifPrefsLoaded.value = true
    let serverEvents: { key: string; enabled: boolean }[]
    let serverHasOverrides: boolean
    try {
      const { data } = await notificationPreferencesApi.get()
      serverEvents = data.events
      serverHasOverrides = data.events.some((e) => {
        const known = NOTIF_EVENTS.find((ev) => ev.id === e.key)
        return known != null && !known.mandatory && e.enabled !== known.default
      })
    } catch {
      return
    }
    applyNotifPrefs(serverEvents)

    if (typeof window !== 'undefined' && !localStorage.getItem(NOTIF_MIGRATED_KEY) && !serverHasOverrides) {
      const local = readNotifPrefs()
      const defaults = defaultNotifPrefs()
      const diff: Record<string, boolean> = {}
      for (const event of NOTIF_EVENTS) {
        if (!event.mandatory && local[event.id] !== defaults[event.id]) {
          diff[event.id] = local[event.id]
        }
      }
      if (Object.keys(diff).length > 0) {
        try {
          const { data } = await notificationPreferencesApi.update(diff)
          applyNotifPrefs(data.events)
        } catch {
          return
        }
      }
      localStorage.setItem(NOTIF_MIGRATED_KEY, '1')
    }
  }

  function setNotifPref(id: string, value: boolean) {
    const event = NOTIF_EVENTS.find((e) => e.id === id)
    if (!event || event.mandatory) {
      return
    }
    const previous = notifPrefs.value[id]
    notifPrefs.value[id] = value
    persistNotifPrefs(notifPrefs.value)
    notificationPreferencesApi.update({ [id]: value }).catch(() => {
      notifPrefs.value[id] = previous
      persistNotifPrefs(notifPrefs.value)
    })
  }

  async function resetNotifPrefs() {
    const defaults = defaultNotifPrefs()
    notifPrefs.value = defaults
    persistNotifPrefs(defaults)
    try {
      const { data } = await notificationPreferencesApi.reset()
      applyNotifPrefs(data.events)
    } catch {
    }
  }



  function resetAppearance() {
    setThemePreference('auto')
    setAutoCloseDelay(AUTO_CLOSE_DELAY_DEFAULT_SEC)
  }


  async function resetAllPrefs() {
    await resetNotifPrefs()
    resetAppearance()
  }

  const autoCloseDelaySec = ref<number>(readAutoCloseDelay())

  function setAutoCloseDelay(seconds: number) {
    if (!Number.isInteger(seconds) || seconds < AUTO_CLOSE_DELAY_MIN_SEC || seconds > AUTO_CLOSE_DELAY_MAX_SEC) {
      return
    }
    autoCloseDelaySec.value = seconds
    persistAutoCloseDelay(seconds)
  }


  const autoCloseDelayMs = computed(() => autoCloseDelaySec.value * 1000)

  async function loadRuntimeStatus() {
    if (runtimeLoaded.value) {
      return
    }

    runtimeLoaded.value = true
    try {
      const { data } = await runtimeApi.status()
      demoMode.value = data.demo_mode
    } catch {
      demoMode.value = false
    }
  }

  const activeNavItem = ref<string>('dashboard')

  function setActiveNavItem(item: string) {
    activeNavItem.value = item
  }


  return {
    themePreference,
    theme,
    isDark,
    demoMode,
    runtimeLoaded,
    setThemePreference,
    notifPrefs,
    notifPrefsLoaded,
    setNotifPref,
    resetNotifPrefs,
    loadNotifPrefs,
    resetAppearance,
    resetAllPrefs,
    autoCloseDelaySec,
    autoCloseDelayMs,
    setAutoCloseDelay,
    loadRuntimeStatus,
    activeNavItem,
    setActiveNavItem,
  }
})
