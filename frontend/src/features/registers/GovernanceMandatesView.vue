<script setup lang="ts">
import { usePageBreadcrumb } from '@/composables/usePageBreadcrumb'
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePageLoader } from '@/composables/usePageLoader'
import { useFormatters } from '@/composables/useFormatters'
import { usePermissions } from '@/composables/usePermissions'
import CTopbar from '@/components/organisms/CTopbar.vue'
import CCard from '@/components/molecules/CCard.vue'
import CPageError from '@/components/organisms/CPageError.vue'
import CPageLoader from '@/components/molecules/CPageLoader.vue'
import CIconPlus from '@/components/atoms/CIconPlus.svg'
import CIconEdit from '@/components/atoms/CIconEdit.svg'
import CIconTrash from '@/components/atoms/CIconTrash.svg'
import GovernanceMandateFormModal from '@/features/registers/GovernanceMandateFormModal.vue'
import CDeleteConfirmModal from '@/components/organisms/CDeleteConfirmModal.vue'
import CPageHeader from '@/components/molecules/CPageHeader.vue'
import CTopbarBreadcrumb from '@/components/molecules/CTopbarBreadcrumb.vue'
import { governanceApi } from '@/api'
import { useBuildingStore } from '@/stores/building'
import type { GovernanceMandate } from '@/types/domain'
import { GOVERNANCE_ROLE_COUNCIL_PRESIDENT, GOVERNANCE_ROLE_SYNDIC } from '@/utils/constants'
const { t } = useI18n()
const { formatDate } = useFormatters()
const { canManageGovernance } = usePermissions()
const buildingName = ref('')
const mandates = ref<GovernanceMandate[]>([])
const canEdit = canManageGovernance
async function loadData() {
  const [building, listRes] = await Promise.all([
    useBuildingStore().fetch(),
    governanceApi.list(),
  ])
  buildingName.value = building.name
  mandates.value = listRes.data
}
const { loading, error, reload } = usePageLoader(loadData)
onMounted(reload)
const activeCount = computed(
  () => mandates.value.filter(m => m.end_date === null).length,
)
const columns = computed(() => [
  { key: 'holder_name', label: t('registers.governance.holder') },
  { key: 'role', label: t('registers.governance.role') },
  { key: 'start_date', label: t('registers.governance.startDate') },
  { key: 'period', label: t('registers.governance.endDate') },
  ...(canEdit.value ? [{ key: 'actions', label: '', numeric: true }] : []),
])
function roleVariant(role: string): 'valid' | 'accent' | 'default' {
  if (role === GOVERNANCE_ROLE_SYNDIC) return 'valid'
  if (role === GOVERNANCE_ROLE_COUNCIL_PRESIDENT) return 'accent'
  return 'default'
}
const showModal = ref(false)
const editing = ref<GovernanceMandate | null>(null)
function openCreate() {
  editing.value = null
  showModal.value = true
}
function openEdit(m: GovernanceMandate) {
  editing.value = m
  showModal.value = true
}
const showDeleteModal = ref(false)
const deletingMandate = ref<GovernanceMandate | null>(null)
function openDelete(m: GovernanceMandate) {
  deletingMandate.value = m
  showDeleteModal.value = true
}
const { crumbs } = usePageBreadcrumb(() => t('registers.governance.title'))
</script>
<template>
  <div class="view-page">
    <CTopbar>
      <template #left>
        <CTopbarBreadcrumb
          :crumbs="crumbs"
        />
      </template>
      <template #right>
        <CBtn
          v-if="canEdit"
          variant="primary"
          size="sm"
          :icon="CIconPlus"
          :title="t('registers.governance.new')"
          shrink="sm"
          @click="openCreate"
        />
      </template>
    </CTopbar>
    <div class="view-container">
      <CPageError
        v-if="error"
        :message="error"
        @retry="reload"
      />
      <CPageLoader v-else-if="loading" />
      <template v-else>
        <CPageHeader
          :eyebrow="t('registers.eyebrow')"
          :title="t('registers.governance.title')"
          :meta="t('registers.governance.summary', { count: mandates.length, active: activeCount })"
        />
        <CEmptyState
          v-if="mandates.length === 0"
          :title="t('registers.governance.empty')"
          size="page"
        >
          <template #icon>
            <CIconShield />
          </template>
          <template
            v-if="canEdit"
            #actions
          >
            <CBtn
              variant="primary"
              size="sm"
              :icon="CIconPlus"
              :title="t('registers.governance.new')"
              @click="openCreate"
            />
          </template>
        </CEmptyState>
        <CCard
          v-else
          class="p-0!"
        >
          <CDataTable
            :columns="columns"
            :rows="mandates"
            row-key="id"
          >
            <template #cell-holder_name="{ row }">
              <strong class="data-md">{{ row.holder_name }}</strong>
            </template>
            <template #cell-role="{ row }">
              <CBadge :variant="roleVariant(row.role)">
                {{ t(`registers.governance.roles.${row.role}`) }}
              </CBadge>
            </template>
            <template #cell-start_date="{ row }">
              {{ formatDate(row.start_date) }}
            </template>
            <template #cell-period="{ row }">
              <CBadge
                v-if="row.end_date === null"
                variant="valid"
              >
                {{ t('registers.governance.active') }}
              </CBadge>
              <span v-else>{{ formatDate(row.end_date) }}</span>
            </template>
            <template #cell-actions="{ row }">
              <div class="action-btns">
                <CBtn
                  variant="icon"
                  size="sm"
                  :icon="CIconEdit"
                  :title="t('common.edit')"
                  :aria-label="t('common.edit')"
                  @click="openEdit(row)"
                />
                <CBtn
                  variant="icon"
                  size="sm"
                  :icon="CIconTrash"
                  class="tone--err"
                  :title="t('common.delete')"
                  :aria-label="t('common.delete')"
                  @click="openDelete(row)"
                />
              </div>
            </template>
          </CDataTable>
        </CCard>
      </template>
    </div>
    <GovernanceMandateFormModal
      v-model:open="showModal"
      :mandate="editing"
      @saved="reload"
    />
    <CDeleteConfirmModal
      v-model:open="showDeleteModal"
      :title="t('registers.governance.deleteTitle')"
      :message="t('registers.governance.deleteMessage', { name: deletingMandate?.holder_name ?? '' })"
      :success-message="t('registers.governance.deleteSuccess')"
      :on-delete="() => governanceApi.delete(deletingMandate!.id).then(() => {})"
      @deleted="reload"
    />
  </div>
</template>
