
import type { Role } from '@/types/domain'

export const ROLES = ['manager', 'board_member', 'co_owner', 'tenant'] as const satisfies readonly Role[]

export const ROLE_MANAGER: Role = 'manager'
export const ROLE_BOARD_MEMBER: Role = 'board_member'
export const ROLE_CO_OWNER: Role = 'co_owner'
export const ROLE_TENANT: Role = 'tenant'


export const MANAGER_ROLES: readonly Role[] = [ROLE_MANAGER, ROLE_BOARD_MEMBER]


export const RESIDENT_ROLES: readonly Role[] = [ROLE_CO_OWNER, ROLE_TENANT]


export const DOCUMENT_ROLES: readonly Role[] = ROLES


export const DEFAULT_DOCUMENT_VISIBLE_ROLES: Role[] = [ROLE_MANAGER, ROLE_BOARD_MEMBER, ROLE_CO_OWNER]
