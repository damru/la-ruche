import { defineStore } from 'pinia'
import { authApi, onboardingApi } from '@/api'
import { tryRefreshSession } from '@/api/client'
import { useBuildingStore } from './building'
import type { AuthUser, Role } from '@/types/domain'

export const useAuthStore = defineStore('auth', () => {
  const user = ref<AuthUser | null>(null)
  const isAuthenticated = computed(() => user.value !== null)
  const needsOnboarding = ref<boolean | null>(null)
  let sessionRestored = false
  function hasRole(role: Role): boolean {
    return user.value?.roles.includes(role) ?? false
  }

  function hasAnyRole(roles: Role[]): boolean {
    return roles.some(r => hasRole(r))
  }

  async function login(email: string, password: string) {
    const { data } = await authApi.login(email, password)
    user.value = {
      user_id:     data.user_id,
      building_id: data.building_id,
      roles:       data.roles,
      last_name:   data.last_name,
      first_name:  data.first_name,
      email,
      phone:       data.phone,
    }
    needsOnboarding.value = false
  }

  async function logout() {
    await authApi.logout()
    user.value = null
    needsOnboarding.value = null
    sessionRestored = false
    useBuildingStore().reset()
  }

  async function restoreSession(): Promise<void> {
    if (sessionRestored) return
    sessionRestored = true

    async function hydrateFromMe(): Promise<boolean> {
      try {
        const { data } = await authApi.me()
        user.value = {
          user_id:     data.user_id,
          building_id: data.building_id,
          roles:       data.roles as Role[],
          last_name:   data.last_name,
          first_name:  data.first_name,
          email:       data.email ?? '',
          phone:       data.phone,
        }
        return true
      } catch {
        return false
      }
    }

    if (await hydrateFromMe()) return

    const refreshed = await tryRefreshSession()
    if (refreshed) {
      await hydrateFromMe()
    }
  }

  async function checkOnboardingStatus() {
    try {
      const { data } = await onboardingApi.status()
      needsOnboarding.value = data.needs_onboarding
    } catch {
      needsOnboarding.value = false
    }
  }

  function setUser(u: AuthUser) {
    user.value = u
  }

  function completeOnboarding(u: AuthUser) {
    user.value = u
    needsOnboarding.value = false
  }

  function clearUser() {
    user.value = null
  }

  return {
    user,
    isAuthenticated,
    needsOnboarding,
    hasRole,
    hasAnyRole,
    login,
    logout,
    restoreSession,
    checkOnboardingStatus,
    setUser,
    completeOnboarding,
    clearUser,
  }
})
