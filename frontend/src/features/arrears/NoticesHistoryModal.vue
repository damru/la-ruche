<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import CModal from '@/components/molecules/CModal.vue'
import CAlert from '@/components/atoms/CAlert.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import CEmptyState from '@/components/atoms/CEmptyState.vue'
import { useFormatters } from '@/composables/useFormatters'
import { arrearsApi } from '@/api'
import { toErrorMessage } from '@/composables/usePageLoader'
import type { ArrearsUnit, FormalNotice } from '@/types/domain'
const props = defineProps<{
  open: boolean
  unit: ArrearsUnit | null
}>()
const emit = defineEmits<{
  'update:open': [value: boolean]
}>()
const { t } = useI18n()
const { formatCurrency, formatDate } = useFormatters()
const notices = ref<FormalNotice[]>([])
const loadError = ref('')
watch(() => props.open, async (open) => {
  if (!open || !props.unit) return
  loadError.value = ''
  notices.value = []
  try {
    const res = await arrearsApi.listNotices(props.unit.unit_id)
    notices.value = res.data
  } catch (err) {
    loadError.value = toErrorMessage(err)
  }
})
</script>
<template>
  <CModal
    :open="open"
    :title="t('arrears.history')"
    @update:open="emit('update:open', $event)"
  >
    <CAlert
      v-if="loadError"
      variant="error"
      :title="t('errors.title')"
    >
      {{ loadError }}
    </CAlert>
    <CEmptyState
      v-else-if="notices.length === 0"
      :title="t('arrears.noNotices')"
    />
    <ul
      v-else
      class="m-0 flex list-none flex-col gap-2 p-0"
    >
      <li
        v-for="notice in notices"
        :key="notice.id"
        class="rounded-radius-md bg-surface-container-low p-3"
      >
        <div class="flex items-baseline justify-between gap-3">
          <strong class="data-md">{{ formatCurrency(notice.amount) }}</strong>
          <span class="text-xs text-on-surface-variant">
            {{ formatDate(notice.sent_at) }} · {{ t(`arrears.methods.${notice.method}`) }}
          </span>
        </div>
        <p
          v-if="notice.note"
          class="mt-1 text-sm text-on-surface-variant"
        >
          {{ notice.note }}
        </p>
        <p
          v-if="notice.proceeding_id"
          class="mt-1 text-sm text-on-surface-variant"
        >
          {{ t('arrears.linkedProceeding') }}
        </p>
      </li>
    </ul>
    <template #footer>
      <CBtn
        variant="ghost"
        :title="t('common.close')"
        @click="emit('update:open', false)"
      />
    </template>
  </CModal>
</template>
