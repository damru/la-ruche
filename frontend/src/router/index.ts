import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import type { Role } from '@/types/domain'
import { DOCUMENT_ROLES, MANAGER_ROLES, ROLE_CO_OWNER, ROLE_MANAGER, ROLES } from '@/utils/roles'
import i18n from '@/i18n'

const LoginView               = () => import('@/features/auth/LoginView.vue')
const AcceptInviteView       = () => import('@/features/auth/AcceptInviteView.vue')
const ResetPasswordView      = () => import('@/features/auth/ResetPasswordView.vue')
const OnboardingView         = () => import('@/features/onboarding/OnboardingView.vue')
const DashboardView          = () => import('@/features/dashboard/DashboardView.vue')
const AssemblyListView       = () => import('@/features/assemblies/AssemblyListView.vue')
const AssemblyDetailView     = () => import('@/features/assemblies/AssemblyDetailView.vue')
const BudgetView             = () => import('@/features/budget/BudgetView.vue')
const AnnexesView            = () => import('@/features/budget/AnnexesView.vue')
const DocumentsView          = () => import('@/features/documents/DocumentsView.vue')
const TasksView              = () => import('@/features/tasks/TasksView.vue')
const TaskTimelineView        = () => import('@/features/tasks/TaskTimelineView.vue')
const ContractsView          = () => import('@/features/contracts/ContractsView.vue')
const ContractDetailView     = () => import('@/features/contracts/ContractDetailView.vue')
const ContractorsView        = () => import('@/features/contractors/ContractorsView.vue')
const ContractorDetailView   = () => import('@/features/contractors/ContractorDetailView.vue')
const ClaimsView             = () => import('@/features/claims/ClaimsView.vue')
const MaintenanceView        = () => import('@/features/maintenance/MaintenanceView.vue')
const CalendarView           = () => import('@/features/calendar/CalendarView.vue')
const ConsultationsView      = () => import('@/features/consultations/ConsultationsView.vue')
const ReportsView            = () => import('@/features/reports/ReportsView.vue')
const ReportDetailView       = () => import('@/features/reports/ReportDetailView.vue')
const ResidentsView          = () => import('@/features/residents/ResidentsView.vue')
const RegistryView           = () => import('@/features/residents/RegistryView.vue')
const JudicialProceedingsView = () => import('@/features/registers/JudicialProceedingsView.vue')
const GovernanceMandatesView  = () => import('@/features/registers/GovernanceMandatesView.vue')
const EtatDateView            = () => import('@/features/registers/EtatDateView.vue')
const UnitChargesView         = () => import('@/features/residents/UnitChargesView.vue')
const MyChargesView           = () => import('@/features/residents/MyChargesView.vue')
const BuildingView            = () => import('@/features/residence/BuildingView.vue')
const AllocationKeysView      = () => import('@/features/residence/AllocationKeysView.vue')
const ProfileView             = () => import('@/features/profile/ProfileView.vue')
const ContractorPage          = () => import('@/features/contractor/ContractorPage.vue')
const AppLayout               = () => import('@/layouts/AppLayout.vue')
const ForbiddenView           = () => import('@/views/ForbiddenView.vue')
const NotFoundView            = () => import('@/views/NotFoundView.vue')

declare module 'vue-router' {
  interface RouteMeta {
    requiresAuth?: boolean
    roles?: Role[]
    title?: string
    public?: boolean
  }
}

const routes: RouteRecordRaw[] = [
  { path: '/login',          name: 'login',         component: LoginView,         meta: { title: 'auth.login' } },
  { path: '/invite/:token',  name: 'invite',        component: AcceptInviteView,  meta: { title: 'auth.acceptInvite' } },
  { path: '/reset/:token',   name: 'reset',         component: ResetPasswordView, meta: { title: 'auth.resetPassword' } },
  { path: '/onboarding',     name: 'onboarding',    component: OnboardingView,    meta: { title: 'page.onboarding' } },
  { path: '/vendor/:token', name: 'contractor', component: ContractorPage, meta: { title: 'page.contractor', public: true } },

  {
    path: '/',
    component: AppLayout,
    meta: { requiresAuth: true },
    children: [
      {
        path: '',
        redirect: '/dashboard',
      },
      {
        path: 'dashboard',
        name: 'dashboard',
        component: DashboardView,
        meta: { title: 'nav.dashboard', roles: [] },
      },
      {
        path: 'meetings',
        name: 'assembly-list',
        component: AssemblyListView,
        meta: { title: 'nav.meetings', roles: [...ROLES] },
      },
      {
        path: 'meetings/:id',
        name: 'assembly-detail',
        component: AssemblyDetailView,
        meta: { title: 'nav.meetings', roles: [...ROLES] },
      },
      {
        path: 'budget',
        name: 'budget',
        component: BudgetView,
        meta: { title: 'nav.budget', roles: [...ROLES] },
      },
      {
        path: 'budget/:id/annexes',
        name: 'budget-annexes',
        component: AnnexesView,
        meta: { title: 'budget.annexes.title', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'documents',
        name: 'documents',
        component: DocumentsView,
        meta: { title: 'common.documents', roles: [...DOCUMENT_ROLES] },
      },
      {
        path: 'tasks',
        name: 'tasks',
        component: TasksView,
        meta: { title: 'nav.tasks', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'tasks/:id',
        name: 'task-detail',
        component: TaskTimelineView,
        meta: { title: 'nav.tasks', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'contractors',
        name: 'contractors',
        component: ContractorsView,
        meta: { title: 'contractors.title', roles: [] },
      },
      {
        path: 'contractors/:id',
        name: 'contractor-detail',
        component: ContractorDetailView,
        meta: { title: 'page.contractorDetail', roles: [] },
      },
      {
        path: 'contracts',
        name: 'contracts',
        component: ContractsView,
        meta: { title: 'nav.contracts', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'contracts/:id',
        name: 'contract-detail',
        component: ContractDetailView,
        meta: { title: 'page.contractDetail', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'claims',
        name: 'claims',
        component: ClaimsView,
        meta: { title: 'nav.claims', roles: [...MANAGER_ROLES] },
      },
      {
        path: 'logbook',
        name: 'maintenance',
        component: MaintenanceView,
        meta: { title: 'nav.maintenance', roles: [...MANAGER_ROLES, ROLE_CO_OWNER] },
      },
      {
        path: 'calendar',
        name: 'calendar',
        component: CalendarView,
        meta: { title: 'nav.calendar', roles: [...DOCUMENT_ROLES] },
      },
      {
        path: 'consultations',
        name: 'consultations',
        component: ConsultationsView,
        meta: { title: 'nav.consultations', roles: [] },
      },
      {
        path: 'reports',
        name: 'reports',
        component: ReportsView,
        meta: { title: 'nav.reports', roles: [] },
      },
      {
        path: 'reports/:id',
        name: 'report-detail',
        component: ReportDetailView,
        meta: { title: 'nav.reports', roles: [] },
      },
      {
        path: 'residents',
        name: 'residents',
        component: ResidentsView,
        meta: { title: 'nav.residents', roles: [ROLE_MANAGER] },
      },
      {
        path: 'residents/:id/charges',
        name: 'unit-charges',
        component: UnitChargesView,
        meta: { title: 'page.unitCharges', roles: [...ROLES] },
      },
      {
        path: 'my-charges',
        name: 'my-charges',
        component: MyChargesView,
        meta: { title: 'nav.myCharges', roles: [ROLE_CO_OWNER] },
      },
      {
        path: 'registry',
        name: 'registry',
        component: RegistryView,
        meta: { title: 'nav.registry', roles: [...ROLES] },
      },
      {
        path: 'judicial-proceedings',
        name: 'judicial-proceedings',
        component: JudicialProceedingsView,
        meta: { title: 'nav.judicialProceedings', roles: [...ROLES] },
      },
      {
        path: 'governance',
        name: 'governance',
        component: GovernanceMandatesView,
        meta: { title: 'nav.governance', roles: [...ROLES] },
      },
      {
        path: 'etat-date',
        name: 'etat-date',
        component: EtatDateView,
        meta: { title: 'registers.etatDate.title', roles: [ROLE_MANAGER] },
      },
      {
        path: 'residence/building',
        name: 'residence-building',
        component: BuildingView,
        meta: { title: 'common.informations', roles: [ROLE_MANAGER] },
      },
      {
        path: 'residence/keys',
        name: 'residence-keys',
        component: AllocationKeysView,
        meta: { title: 'allocationKeys.title', roles: [ROLE_MANAGER] },
      },
      {
        path: 'profile',
        name: 'profile',
        component: ProfileView,
        meta: { title: 'nav.account', roles: [] },
      },
      { path: 'profile/account',       redirect: '/profile' },
      { path: 'profile/notifications', redirect: '/profile' },
      {
        path: 'settings',
        redirect: '/residence/building',
      },
    ],
  },

  { path: '/403', name: 'forbidden', component: ForbiddenView, meta: { title: 'page.forbidden' } },
  { path: '/:pathMatch(.*)*', name: 'not-found', component: NotFoundView, meta: { title: 'page.notFound' } },
]

const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior: () => ({ top: 0 }),
})

router.beforeEach(async (to) => {
  const auth = useAuthStore()

  document.title = to.meta.title ? `${i18n.global.t(to.meta.title)} â La Ruche` : 'La Ruche'

  if (to.meta.public) return true

  await auth.restoreSession()

  if (auth.needsOnboarding === null) {
    await auth.checkOnboardingStatus()
  }

  if (auth.needsOnboarding && to.name !== 'onboarding') {
    return { name: 'onboarding' }
  }

  if (!auth.needsOnboarding && to.name === 'onboarding') {
    return auth.isAuthenticated ? { name: 'dashboard' } : { name: 'login' }
  }

  if (!to.meta.requiresAuth) return true

  if (!auth.isAuthenticated) {
    return { name: 'login', query: { redirect: to.fullPath } }
  }

  const requiredRoles = to.meta.roles ?? []
  if (requiredRoles.length > 0 && !auth.hasAnyRole(requiredRoles)) {
    return { name: 'forbidden' }
  }

  return true
})

export default router
