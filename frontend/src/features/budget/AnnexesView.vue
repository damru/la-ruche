<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { useFormatters } from '@/composables/useFormatters'
import { usePageLoader, toErrorMessage } from '@/composables/usePageLoader'
import { usePermissions } from '@/composables/usePermissions'
import CTopbar from '@/components/organisms/CTopbar.vue'
import CTopbarBreadcrumb from '@/components/molecules/CTopbarBreadcrumb.vue'
import CPageLoader from '@/components/molecules/CPageLoader.vue'
import CPageError from '@/components/organisms/CPageError.vue'
import CPageHeader from '@/components/molecules/CPageHeader.vue'
import CSectionHeader from '@/components/molecules/CSectionHeader.vue'
import CCard from '@/components/molecules/CCard.vue'
import CTabs, { type Tab } from '@/components/atoms/CTabs.vue'
import CAlert from '@/components/atoms/CAlert.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import CDataTable from '@/components/molecules/CDataTable.vue'
import CFormInput from '@/components/atoms/CFormInput.vue'
import CIconArrowLeft from '@/components/atoms/CIconArrowLeft.svg'
import CIconPrint from '@/components/atoms/CIconReceipt.svg'
import CIconCheck from '@/components/atoms/CIconCheck.svg'
import type { Column } from '@/components/molecules/CDataTable.vue'
import { annexesApi, buildingApi } from '@/api'
import type { Annexes, AnnexManualKey } from '@/types/domain'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const { formatCurrency, formatDate } = useFormatters()
const perms = usePermissions()
const canEdit = perms.canAdministerBudget

const budgetId = String(route.params.id)
const buildingName = ref('')
const annexes = ref<Annexes | null>(null)

const tabs: Tab[] = [
  { value: 'annex-i', label: t('budget.annexes.annexI') },
  { value: 'annex-ii', label: t('budget.annexes.annexII') },
  { value: 'annex-iii', label: t('budget.annexes.annexIII') },
]
const activeTab = ref('annex-ii')

const annexIReceivableColumns = computed<Column<Record<string, unknown>>[]>(() => [
  { key: 'unit_number', label: t('budget.annexes.unit') },
  { key: 'amount', label: t('budget.annexes.receivables'), align: 'right', numeric: true },
])
const annexIIColumns = computed<Column<Record<string, unknown>>[]>(() => [
  { key: 'account_code', label: t('budget.annexes.accountCode') },
  { key: 'budgeted', label: t('budget.annexes.budgeted'), align: 'right', numeric: true },
  { key: 'actual', label: t('budget.annexes.actual'), align: 'right', numeric: true },
  { key: 'variance', label: t('budget.annexes.variance'), align: 'right', numeric: true },
])

const receivableRows = computed(() =>
  (annexes.value?.annex_i.receivables ?? []).map(r => ({
    id: r.unit_id,
    unit_number: r.unit_number,
    amount: formatCurrency(r.amount),
  })),
)
const annexIIRows = computed(() =>
  (annexes.value?.annex_ii.rows ?? []).map(r => ({
    id: r.account_code ?? 'uncoded',
    account_code: r.account_code ?? t('budget.annexes.uncoded'),
    budgeted: formatCurrency(r.budgeted),
    actual: formatCurrency(r.actual),
    variance: formatCurrency(r.variance),
  })),
)

const missingI = computed<AnnexManualKey[]>(() => annexes.value?.annex_i.manual_values_missing ?? [])
const missingIII = computed<AnnexManualKey[]>(() => annexes.value?.annex_iii.manual_values_missing ?? [])
const hasMissing = computed(() => missingI.value.length > 0 || missingIII.value.length > 0)
function missingLabel(key: AnnexManualKey): string {
  return t(`budget.annexes.keys.${key}`)
}

// Saisie manuelle (syndic) : valeurs non dérivables de l'application.
type ManualField = { key: AnnexManualKey; value: string }
const manualFields = ref<ManualField[]>([])
const saving = ref(false)
const savedAt = ref<string | null>(null)
const saveError = ref<string | null>(null)

function initManualFields(data: Annexes) {
  const current: Record<string, string | null> = {
    bank_balance_current: data.annex_i.bank_balance_current,
    bank_balance_works_fund: data.annex_i.bank_balance_works_fund,
    supplier_debts: data.annex_i.supplier_debts,
    works_fund_spent: data.annex_iii.spent,
  }
  const keys: AnnexManualKey[] = ['bank_balance_current', 'bank_balance_works_fund', 'supplier_debts', 'works_fund_spent']
  manualFields.value = keys.map(key => ({
    key,
    value: current[key] ?? '',
  }))
}

async function saveManualValues() {
  saving.value = true
  saveError.value = null
  try {
    const values: Record<string, string> = {}
    for (const field of manualFields.value) {
      if (field.value.trim() !== '') values[field.key] = field.value.trim().replace(',', '.')
    }
    await annexesApi.updateManualValues(budgetId, values)
    savedAt.value = new Date().toISOString()
    const refreshed = await annexesApi.get(budgetId)
    annexes.value = refreshed.data
    initManualFields(refreshed.data)
  } catch (err) {
    saveError.value = toErrorMessage(err)
  } finally {
    saving.value = false
  }
}

const { loading, error, reload } = usePageLoader(async () => {
  const [annexesRes, buildingRes] = await Promise.all([
    annexesApi.get(budgetId),
    buildingApi.get(),
  ])
  annexes.value = annexesRes.data
  buildingName.value = buildingRes.data.name
  initManualFields(annexesRes.data)
})
onMounted(reload)

function goBack() {
  router.push({ name: 'budget' })
}
function print() {
  window.print()
}
</script>
<template>
  <div class="view-page">
    <CTopbar class="print:hidden">
      <template #left>
        <CTopbarBreadcrumb
          :crumbs="[
            { label: buildingName || '…' },
            { label: t('nav.budget'), to: { name: 'budget' } },
            { label: t('budget.annexes.title') },
          ]"
        />
      </template>
      <template #right>
        <CBtn
          variant="ghost"
          size="sm"
          :icon="CIconArrowLeft"
          :title="t('common.back')"
          shrink="sm"
          @click="goBack"
        />
        <CBtn
          variant="primary"
          size="sm"
          :icon="CIconPrint"
          :title="t('budget.annexes.print')"
          shrink="sm"
          @click="print"
        />
      </template>
    </CTopbar>
    <div class="view-container">
      <CPageLoader v-if="loading" />
      <CPageError
        v-else-if="error"
        :message="error"
        @retry="reload"
      />
      <template v-else-if="annexes">
        <CPageHeader
          :eyebrow="t('page.eyebrows.budget')"
          :title="t('budget.annexes.title')"
          :meta="t('budget.annexes.generatedAt', { year: annexes.annex_ii.fiscal_year, date: formatDate(annexes.annex_ii.generated_at, 'datetime') })"
        />
        <CAlert
          v-if="hasMissing"
          variant="warning"
          :title="t('budget.annexes.manualValuesMissing')"
          class="print:hidden"
        >
          <p>{{ t('budget.annexes.manualValuesHint') }}</p>
          <p class="mt-1">
            {{ [...missingI, ...missingIII].map(missingLabel).join(' · ') }}
          </p>
        </CAlert>

        <CTabs
          v-model="activeTab"
          variant="tab"
          :tabs="tabs"
          class="print:hidden"
        />

        <!-- Annexe I — État financier -->
        <CCard :class="activeTab === 'annex-i' ? '' : 'hidden print:block'">
          <CSectionHeader :title="t('budget.annexes.annexI')" />
          <CDataTable
            :columns="annexIReceivableColumns"
            :rows="receivableRows"
            :empty-text="t('budget.annexes.empty')"
          />
          <dl class="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-2 print:grid-cols-2">
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.receivablesTotal') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_i.receivables_total) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.worksFundCalled') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_i.works_fund_called) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.worksFundCollected') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_i.works_fund_collected) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.bankBalanceCurrent') }}</dt>
              <dd class="font-medium">
                {{ annexes.annex_i.bank_balance_current === null ? t('budget.annexes.missing') : formatCurrency(annexes.annex_i.bank_balance_current) }}
              </dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.bankBalanceWorksFund') }}</dt>
              <dd class="font-medium">
                {{ annexes.annex_i.bank_balance_works_fund === null ? t('budget.annexes.missing') : formatCurrency(annexes.annex_i.bank_balance_works_fund) }}
              </dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.supplierDebts') }}</dt>
              <dd class="font-medium">
                {{ annexes.annex_i.supplier_debts === null ? t('budget.annexes.missing') : formatCurrency(annexes.annex_i.supplier_debts) }}
              </dd>
            </div>
          </dl>
        </CCard>

        <!-- Annexe II — Compte de gestion général -->
        <CCard :class="activeTab === 'annex-ii' ? '' : 'hidden print:block'">
          <CSectionHeader :title="t('budget.annexes.annexII')" />
          <CDataTable
            :columns="annexIIColumns"
            :rows="annexIIRows"
            :empty-text="t('budget.annexes.empty')"
          />
          <dl class="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-3 print:grid-cols-3">
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.budgeted') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_ii.total_budgeted) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.actual') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_ii.total_actual) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.variance') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_ii.total_variance) }}</dd>
            </div>
          </dl>
        </CCard>

        <!-- Annexe III — Compte de gestion du fonds travaux -->
        <CCard :class="activeTab === 'annex-iii' ? '' : 'hidden print:block'">
          <CSectionHeader :title="t('budget.annexes.annexIII')" />
          <dl class="grid grid-cols-1 gap-2 sm:grid-cols-2 print:grid-cols-2">
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.called') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_iii.called) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.collected') }}</dt>
              <dd class="font-medium">{{ formatCurrency(annexes.annex_iii.collected) }}</dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.spent') }}</dt>
              <dd class="font-medium">
                {{ annexes.annex_iii.spent === null ? t('budget.annexes.missing') : formatCurrency(annexes.annex_iii.spent) }}
              </dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt>{{ t('budget.annexes.balance') }}</dt>
              <dd class="font-medium">
                {{ annexes.annex_iii.balance === null ? t('budget.annexes.missing') : formatCurrency(annexes.annex_iii.balance) }}
              </dd>
            </div>
          </dl>
        </CCard>

        <!-- Saisie des valeurs manuelles (syndic) -->
        <CCard
          v-if="canEdit"
          class="print:hidden"
        >
          <CSectionHeader :title="t('budget.annexes.manualValues')" />
          <p class="mb-4 text-sm text-on-surface-variant">
            {{ t('budget.annexes.manualValuesHint') }}
          </p>
          <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <CFormInput
              v-for="field in manualFields"
              :key="field.key"
              v-model="field.value"
              type="number"
              step="0.01"
              inputmode="decimal"
              :label="t(`budget.annexes.keys.${field.key}`)"
            />
          </div>
          <p
            v-if="saveError"
            class="mt-2 text-sm text-error"
          >
            {{ saveError }}
          </p>
          <p
            v-else-if="savedAt"
            class="mt-2 text-sm text-success"
          >
            {{ t('budget.annexes.saved') }}
          </p>
          <div class="mt-4">
            <CBtn
              variant="primary"
              size="sm"
              :icon="CIconCheck"
              :title="t('budget.annexes.saveManualValues')"
              :loading="saving"
              :disabled="saving"
              @click="saveManualValues"
            />
          </div>
        </CCard>
      </template>
    </div>
  </div>
</template>