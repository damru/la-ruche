<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import CModal from '@/components/molecules/CModal.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import CEmptyState from '@/components/atoms/CEmptyState.vue'
import { useFormatters } from '@/composables/useFormatters'
import { arrearsApi } from '@/api'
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
watch(() => props.open, async (open) => {
  if (!open || !props.unit) return
  const res = await arrearsApi.listNotices(props.unit.unit_id)
  notices.value = res.data
})
</script>
<template>
  <CModal
    :open="open"
    :title="t('arrears.history')"
    @update:open="emit('update:open', $event)"
  >
    <CEmptyState
      v-if="notices.length === 0"
      :title="t('arrears.noNotices')"
    />
    <ul
      v-else
      class="notices"
    >
      <li
        v-for="notice in notices"
        :key="notice.id"
        class="notices__item"
      >
        <div class="notices__line">
          <strong class="data-md">{{ formatCurrency(notice.amount) }}</strong>
          <span class="text-xs text-on-surface-variant">
            {{ formatDate(notice.sent_at) }} · {{ t(`arrears.methods.${notice.method}`) }}
          </span>
        </div>
        <p
          v-if="notice.note"
          class="notices__note"
        >
          {{ notice.note }}
        </p>
        <p
          v-if="notice.proceeding_id"
          class="notices__note"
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
<style scoped>
.notices {
  list-style: none;
  padding: 0;
  margin: 0;
  display: flex;
  flex-direction: column;
}
.notices__item {
  padding: var(--space-3) 0;
  border-bottom: 1px solid var(--color-outline-variant);
}
.notices__item:last-child {
  border-bottom: none;
}
.notices__line {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  gap: var(--space-3);
}
.notices__note {
  margin: var(--space-1) 0 0;
  font-size: var(--text-sm);
  color: var(--color-on-surface-variant);
}
</style>
