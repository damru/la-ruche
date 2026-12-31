<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import CModal from '@/components/molecules/CModal.vue'
import CForm from '@/components/molecules/CForm.vue'
import CFormInput from '@/components/atoms/CFormInput.vue'
import CFormSelect from '@/components/atoms/CFormSelect.vue'
import CFormTextarea from '@/components/atoms/CFormTextarea.vue'
import CFormActions from '@/components/molecules/CFormActions.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import { arrearsApi } from '@/api'
import { useFormFeedback } from '@/composables/useFormFeedback'
import { useAutoClose } from '@/composables/useAutoClose'
import { toErrorMessage } from '@/composables/usePageLoader'
import { useUiStore } from '@/stores/ui'
import { NOTICE_METHODS, DEFAULT_NOTICE_METHOD } from '@/utils/constants'
import type { ArrearsUnit } from '@/types/domain'
const props = defineProps<{
  open: boolean
  unit: ArrearsUnit | null
}>()
const emit = defineEmits<{
  'update:open': [value: boolean]
  'saved': []
}>()
const { t } = useI18n()
const ui = useUiStore()
const feedback = useFormFeedback()
const { schedule: scheduleClose, forceExpire: forceClose } = useAutoClose()
const saving = ref(false)
const form = ref({ sent_at: '', amount: '', method: DEFAULT_NOTICE_METHOD, note: '' })
const methodOptions = NOTICE_METHODS.map(value => ({ value, label: t(`arrears.methods.${value}`) }))
watch(() => props.open, (open) => {
  if (!open) {
    forceClose()
    feedback.reset()
    return
  }
  feedback.reset()
  form.value = {
    sent_at: new Date().toISOString().slice(0, 10),
    amount: String(props.unit?.outstanding_due ?? ''),
    method: DEFAULT_NOTICE_METHOD,
    note: '',
  }
})
async function save() {
  if (feedback.status.value === 'success') { forceClose(); return }
  const unit = props.unit
  if (!unit) return
  if (!form.value.sent_at || !form.value.amount) {
    feedback.setError(t('arrears.noticeFieldsRequired'))
    return
  }
  saving.value = true
  feedback.reset()
  try {
    await arrearsApi.createNotice(unit.unit_id, {
      sent_at: form.value.sent_at,
      amount: form.value.amount,
      method: form.value.method,
      note: form.value.note.trim() || undefined,
    })
    feedback.setSuccess(t('common.saved'))
    emit('saved')
    scheduleClose(() => { emit('update:open', false) })
  } catch (err) {
    feedback.setError(toErrorMessage(err))
  } finally {
    saving.value = false
  }
}
</script>
<template>
  <CModal
    :open="open"
    :title="t('arrears.newNotice')"
    @update:open="emit('update:open', $event)"
  >
    <CForm
      id="notice-form"
      @submit="save"
    >
      <CFormInput
        v-model="form.sent_at"
        :label="t('arrears.sentAt')"
        type="date"
        required
      />
      <CFormInput
        v-model="form.amount"
        :label="t('arrears.claimedAmount')"
        type="number"
        step="0.01"
        required
      />
      <CFormSelect
        v-model="form.method"
        :label="t('arrears.method')"
        :options="methodOptions"
        required
      />
      <CFormTextarea
        v-model="form.note"
        :label="t('arrears.note')"
        :rows="3"
        class="col-span-full"
      />
    </CForm>
    <template #footer>
      <CFormActions
        :status="feedback.status.value"
        :message="feedback.message.value"
      >
        <CBtn
          variant="ghost"
          :title="t('common.cancel')"
          @click="emit('update:open', false)"
        />
        <CBtn
          variant="primary"
          type="submit"
          form="notice-form"
          :title="t('common.save')"
          :loading="saving"
          :closing="feedback.status.value === 'success'"
          :closing-duration-ms="ui.autoCloseDelayMs"
        />
      </CFormActions>
    </template>
  </CModal>
</template>
