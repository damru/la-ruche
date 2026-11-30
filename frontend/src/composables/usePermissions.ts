
import { computed, type ComputedRef } from 'vue'
import { useAuthStore } from '@/stores/auth'
import {
  MANAGER_ROLES,
  RESIDENT_ROLES,
  ROLE_BOARD_MEMBER,
  ROLE_CO_OWNER,
  ROLE_MANAGER,
  ROLE_TENANT,
} from '@/utils/roles'
import type { CalendarSource, Role } from '@/types/domain'

interface Permissions {

  canViewGM: ComputedRef<boolean>

  isTenantOnly: ComputedRef<boolean>

  canVoteGM: ComputedRef<boolean>

  canRecordGMVotes: ComputedRef<boolean>

  canManageGM: ComputedRef<boolean>


  canViewConsultation: ComputedRef<boolean>

  canVoteConsultation: ComputedRef<boolean>

  canManageConsultation: ComputedRef<boolean>

  canInitiateConsultation: ComputedRef<boolean>


  canViewBudget: ComputedRef<boolean>

  canManageBudget: ComputedRef<boolean>

  canAdministerBudget: ComputedRef<boolean>

  canViewMyCharges: ComputedRef<boolean>

  canViewTask: ComputedRef<boolean>
  canManageTask: ComputedRef<boolean>
  canAdministerTask: ComputedRef<boolean>

  canViewContract: ComputedRef<boolean>
  canManageContract: ComputedRef<boolean>
  canAdministerContract: ComputedRef<boolean>

  canViewDocument: ComputedRef<boolean>
  canManageDocument: ComputedRef<boolean>


  canViewLogbook: ComputedRef<boolean>
  canManageLogbook: ComputedRef<boolean>

  canViewReport: ComputedRef<boolean>
  canManageReport: ComputedRef<boolean>

  canAdministerReport: ComputedRef<boolean>

  canCommentReport: ComputedRef<boolean>

  canViewClaim: ComputedRef<boolean>
  canManageClaim: ComputedRef<boolean>

  canManageClaimNotes: ComputedRef<boolean>

  canViewUnit: ComputedRef<boolean>
  canManageUnit: ComputedRef<boolean>

  canViewUsers: ComputedRef<boolean>
  canManageUsers: ComputedRef<boolean>

  canViewAccounting: ComputedRef<boolean>
  canManageAccounting: ComputedRef<boolean>

  canViewCalendar: ComputedRef<boolean>
  canManageCalendar: ComputedRef<boolean>

  canViewCalendarSource: (source: CalendarSource) => boolean

  canViewEtatDate: ComputedRef<boolean>
  canManageEtatDate: ComputedRef<boolean>

  canViewJudicial: ComputedRef<boolean>
  canManageJudicial: ComputedRef<boolean>

  canViewGovernance: ComputedRef<boolean>
  canManageGovernance: ComputedRef<boolean>

  canManageContractor: ComputedRef<boolean>
}

export function usePermissions(): Permissions {
  const auth = useAuthStore()

  const hasRole = (role: Role): boolean => auth.hasRole(role)
  const hasAnyRole = (roles: readonly Role[]): boolean => auth.hasAnyRole([...roles])
  const isAuthenticated = computed(() => auth.isAuthenticated)


  const canViewGM = computed(() => isAuthenticated.value)
  const isTenantOnly = computed(() => hasRole(ROLE_TENANT) && !hasRole(ROLE_CO_OWNER))
  const canVoteGM = computed(() => hasRole(ROLE_CO_OWNER))
  const canRecordGMVotes = computed(() =>
    hasAnyRole([ROLE_MANAGER, ROLE_BOARD_MEMBER, ROLE_CO_OWNER]),
  )
  const canManageGM = computed(() => hasRole(ROLE_MANAGER))


  const canViewConsultation = computed(() => isAuthenticated.value)
  const canVoteConsultation = computed(() => hasAnyRole(RESIDENT_ROLES))
  const canManageConsultation = computed(() => hasAnyRole(MANAGER_ROLES))
  const canInitiateConsultation = computed(() => isAuthenticated.value)


  const canViewBudget = computed(() => isAuthenticated.value)
  const canManageBudget = computed(() => hasAnyRole(MANAGER_ROLES))
  const canAdministerBudget = computed(() => hasRole(ROLE_MANAGER))
  const canViewMyCharges = computed(() => hasRole(ROLE_CO_OWNER))


  const canViewTask = computed(() => isAuthenticated.value)
  const canManageTask = computed(() => hasAnyRole(MANAGER_ROLES))
  const canAdministerTask = computed(() => hasRole(ROLE_MANAGER))


  const canViewContract = computed(() => hasAnyRole(MANAGER_ROLES))
  const canManageContract = computed(() => hasAnyRole(MANAGER_ROLES))
  const canAdministerContract = computed(() => hasRole(ROLE_MANAGER))


  const canViewDocument = computed(() => isAuthenticated.value)
  const canManageDocument = computed(() => hasAnyRole(MANAGER_ROLES))



  const canViewLogbook = computed(() =>
    hasAnyRole([ROLE_MANAGER, ROLE_BOARD_MEMBER, ROLE_CO_OWNER]),
  )
  const canManageLogbook = computed(() => hasAnyRole(MANAGER_ROLES))


  const canViewReport = computed(() => isAuthenticated.value)
  const canManageReport = computed(() => hasAnyRole(MANAGER_ROLES))
  const canAdministerReport = computed(() => hasRole(ROLE_MANAGER))
  const canCommentReport = computed(() => hasAnyRole(MANAGER_ROLES))


  const canViewClaim = computed(() => isAuthenticated.value)
  const canManageClaim = computed(() => hasRole(ROLE_MANAGER))
  const canManageClaimNotes = computed(() => hasAnyRole(MANAGER_ROLES))


  const canViewUnit = computed(() => isAuthenticated.value)
  const canManageUnit = computed(() => hasRole(ROLE_MANAGER))


  const canViewUsers = computed(() => hasAnyRole(MANAGER_ROLES))
  const canManageUsers = computed(() => hasRole(ROLE_MANAGER))


  const canViewAccounting = computed(() => hasAnyRole(MANAGER_ROLES))
  const canManageAccounting = computed(() => hasRole(ROLE_MANAGER))


  const canViewCalendar = computed(() => isAuthenticated.value)
  const canManageCalendar = computed(() => hasAnyRole(MANAGER_ROLES))
  const canViewCalendarSource = (source: CalendarSource): boolean =>
    source === 'meeting' || source === 'manual'
      ? isAuthenticated.value
      : hasAnyRole(MANAGER_ROLES)



  const canViewEtatDate = computed(() => isAuthenticated.value)
  const canManageEtatDate = computed(() => hasRole(ROLE_MANAGER))


  const canViewJudicial = computed(() => isAuthenticated.value)
  const canManageJudicial = computed(() => hasRole(ROLE_MANAGER))


  const canViewGovernance = computed(() => isAuthenticated.value)
  const canManageGovernance = computed(() => hasRole(ROLE_MANAGER))


  const canManageContractor = computed(() => hasAnyRole(MANAGER_ROLES))

  return {
    canViewGM,
    isTenantOnly,
    canVoteGM,
    canRecordGMVotes,
    canManageGM,
    canViewConsultation,
    canVoteConsultation,
    canManageConsultation,
    canInitiateConsultation,
    canViewBudget,
    canManageBudget,
    canAdministerBudget,
    canViewMyCharges,
    canViewTask,
    canManageTask,
    canAdministerTask,
    canViewContract,
    canManageContract,
    canAdministerContract,
    canViewDocument,
    canManageDocument,
    canViewLogbook,
    canManageLogbook,
    canViewReport,
    canManageReport,
    canAdministerReport,
    canCommentReport,
    canViewClaim,
    canManageClaim,
    canManageClaimNotes,
    canViewUnit,
    canManageUnit,
    canViewUsers,
    canManageUsers,
    canViewAccounting,
    canManageAccounting,
    canViewCalendar,
    canManageCalendar,
    canViewCalendarSource,
    canViewEtatDate,
    canManageEtatDate,
    canViewJudicial,
    canManageJudicial,
    canViewGovernance,
    canManageGovernance,
    canManageContractor,
  }
}
