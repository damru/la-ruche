<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import CModal from '@/components/molecules/CModal.vue'
import CForm from '@/components/molecules/CForm.vue'
import CFormInput from '@/components/atoms/CFormInput.vue'
import CFormActions from '@/components/molecules/CFormActions.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import { arrearsApi, judicialProceedingsApi } from '@/api'
import { useFormFeedback } from '@/composables/useFormFeedback'
import { useAutoClose } from '@/composables/useAutoClose'
import { toErrorMessage } from '@/composables/usePageLoader'
import { useUiStore } from '@/stores/ui'
import { useBuildingStore } from '@/stores/building'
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
const buildingStore = useBuildingStore()
const feedback = useFormFeedback()
const { schedule: scheduleClose, forceExpire: forceClose } = useAutoClose()
const saving = ref(false)
const form = ref({ subject: '', defendant: '' })
watch(() => props.open, (open) => {
  if (!open) {
    forceClose()
    feedback.reset()
    return
  }
  feedback.reset()
  form.value = {
    subject: t('arrears.proceedingSubject', { unit: props.unit?.unit_number ?? '' }),
    defendant: props.unit?.owner_name ?? '',
  }
})
async function save() {
  if (feedback.status.value === 'success') { forceClose(); return }
  const unit = props.unit
  if (!unit) return
  if (!form.value.subject.trim() || !form.value.defendant.trim()) {
    feedback.setError(t('arrears.proceedingFieldsRequired'))
    return
  }
  saving.value = true
  feedback.reset()
  try {
    // The proceeding is created first, then attached to the latest notice.
    const notices = await arrearsApi.listNotices(unit.unit_id)
    const latest = notices.data[0]
    if (!latest) {
      feedback.setError(t('arrears.noNoticeToLink'))
      return
    }
    const created = await judicialProceedingsApi.create({
      proceeding_type: 'debt_recovery',
      subject: form.value.subject.trim(),
      claimant: buildingStore.building?.name ?? t('arrears.proceedingClaimant'),
      defendant: form.value.defendant.trim(),
      opened_at: new Date().toISOString().slice(0, 10),
    })
    await arrearsApi.linkProceeding(latest.id, created.data.id)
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
    :title="t('arrears.openProceeding')"
    @update:open="emit('update:open', $event)"
  >
    <CForm
      id="proceeding-form"
      @submit="save"
    >
      <CFormInput
        v-model="form.subject"
        :label="t('arrears.proceedingSubjectLabel')"
        required
      />
      <CFormInput
        v-model="form.defendant"
        :label="t('arrears.proceedingDefendant')"
        required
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
          form="proceeding-form"
          :title="t('common.save')"
          :loading="saving"
          :closing="feedback.status.value === 'success'"
          :closing-duration-ms="ui.autoCloseDelayMs"
        />
      </CFormActions>
    </template>
  </CModal>
</template>
