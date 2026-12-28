<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePageLoader } from '@/composables/usePageLoader'
import { useFormatters } from '@/composables/useFormatters'
import { usePermissions } from '@/composables/usePermissions'
import CTopbar from '@/components/organisms/CTopbar.vue'
import CCard from '@/components/molecules/CCard.vue'
import CPageError from '@/components/organisms/CPageError.vue'
import CPageLoader from '@/components/molecules/CPageLoader.vue'
import CPageHeader from '@/components/molecules/CPageHeader.vue'
import CTopbarBreadcrumb from '@/components/molecules/CTopbarBreadcrumb.vue'
import CBadge from '@/components/atoms/CBadge.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import CDataText from '@/components/atoms/CDataText.vue'
import CEmptyState from '@/components/atoms/CEmptyState.vue'
import CDataTable from '@/components/molecules/CDataTable.vue'
import CIconPlus from '@/components/atoms/CIconPlus.svg'
import CIconBook from '@/components/atoms/CIconBook.svg'
import CIconScale from '@/components/atoms/CIconScale.svg'
import CreateFormalNoticeModal from '@/features/arrears/CreateFormalNoticeModal.vue'
import NoticesHistoryModal from '@/features/arrears/NoticesHistoryModal.vue'
import LinkProceedingModal from '@/features/arrears/LinkProceedingModal.vue'
import { arrearsApi } from '@/api'
import { useBuildingStore } from '@/stores/building'
import type { ArrearsUnit } from '@/types/domain'
const { t } = useI18n()
const { formatCurrency, formatDate } = useFormatters()
const perms = usePermissions()
const canManage = perms.canManageAccounting
const buildingName = ref('')
const debtors = ref<ArrearsUnit[]>([])
const noticeTarget = ref<ArrearsUnit | null>(null)
const historyTarget = ref<ArrearsUnit | null>(null)
const proceedingTarget = ref<ArrearsUnit | null>(null)
async function loadData() {
  const [building, listRes] = await Promise.all([
    useBuildingStore().fetch(),
    arrearsApi.list(),
  ])
  buildingName.value = building.name
  debtors.value = listRes.data
}
const { loading, error, reload } = usePageLoader(loadData)
onMounted(reload)
const totalDue = computed(() =>
  debtors.value.reduce((sum, d) => sum + Number(d.outstanding_due), 0),
)
const acceleratingCount = computed(
  () => debtors.value.filter(d => d.acceleration_triggered).length,
)
const columns = computed(() => [
  { key: 'unit', label: t('arrears.unit') },
  { key: 'owner', label: t('arrears.owner') },
  { key: 'outstanding_due', label: t('arrears.outstanding'), numeric: true },
  { key: 'oldest_due_date', label: t('arrears.oldestDue') },
  { key: 'last_notice', label: t('arrears.lastNotice') },
  { key: 'status', label: t('status') },
  ...(canManage.value ? [{ key: 'actions', label: '', numeric: true }] : []),
])
function openNotice(unit: ArrearsUnit) {
  noticeTarget.value = unit
}
function openHistory(unit: ArrearsUnit) {
  historyTarget.value = unit
}
function openProceeding(unit: ArrearsUnit) {
  proceedingTarget.value = unit
}
</script>
<template>
  <div class="view-page">
    <CTopbar>
      <template #left>
        <CTopbarBreadcrumb
          :crumbs="[
            { label: buildingName || '…' },
            { label: t('arrears.title') },
          ]"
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
          :eyebrow="t('nav.groups.finance')"
          :title="t('arrears.title')"
          :meta="t('arrears.summary', { count: debtors.length, amount: formatCurrency(totalDue) })"
        />
        <CEmptyState
          v-if="debtors.length === 0"
          :title="t('arrears.empty')"
          size="page"
        >
          <template #icon>
            <CIconBook />
          </template>
        </CEmptyState>
        <CCard
          v-else
          class="p-0!"
        >
          <CDataTable
            :columns="columns"
            :rows="debtors"
            row-key="unit_id"
          >
            <template #cell-unit="{ row }">
              <strong class="data-md">{{ row.unit_number }}</strong>
            </template>
            <template #cell-owner="{ row }">
              {{ row.owner_name ?? '—' }}
            </template>
            <template #cell-outstanding_due="{ row }">
              <CDataText>{{ formatCurrency(row.outstanding_due) }}</CDataText>
            </template>
            <template #cell-oldest_due_date="{ row }">
              {{ formatDate(row.oldest_due_date) }}
            </template>
            <template #cell-last_notice="{ row }">
              {{ formatDate(row.last_notice_sent_at) }}
            </template>
            <template #cell-status="{ row }">
              <CBadge
                v-if="row.acceleration_triggered"
                variant="err"
                :title="t('arrears.accelerationHint', { amount: formatCurrency(row.accelerated_total) })"
              >
                {{ t('arrears.acceleration') }}
              </CBadge>
              <CBadge
                v-else
                variant="warn"
              >
                {{ t('arrears.overdue') }}
              </CBadge>
            </template>
            <template #cell-actions="{ row }">
              <div class="action-btns">
                <CBtn
                  variant="icon"
                  :icon="CIconPlus"
                  :title="t('arrears.newNotice')"
                  :aria-label="t('arrears.newNotice')"
                  @click="openNotice(row)"
                />
                <CBtn
                  variant="icon"
                  :icon="CIconBook"
                  :title="t('arrears.history')"
                  :aria-label="t('arrears.history')"
                  @click="openHistory(row)"
                />
                <CBtn
                  v-if="row.acceleration_triggered && !row.proceeding_id"
                  variant="icon"
                  :icon="CIconScale"
                  :title="t('arrears.openProceeding')"
                  :aria-label="t('arrears.openProceeding')"
                  @click="openProceeding(row)"
                />
              </div>
            </template>
          </CDataTable>
        </CCard>
      </template>
    </div>
    <CreateFormalNoticeModal
      :open="noticeTarget !== null"
      :unit="noticeTarget"
      @update:open="noticeTarget = $event ? noticeTarget : null"
      @saved="reload"
    />
    <NoticesHistoryModal
      :open="historyTarget !== null"
      :unit="historyTarget"
      @update:open="historyTarget = $event ? historyTarget : null"
    />
    <LinkProceedingModal
      :open="proceedingTarget !== null"
      :unit="proceedingTarget"
      @update:open="proceedingTarget = $event ? proceedingTarget : null"
      @saved="reload"
    />
  </div>
</template>
