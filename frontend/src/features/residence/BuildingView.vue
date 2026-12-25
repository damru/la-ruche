<script setup lang="ts">
import { usePageBreadcrumb } from '@/composables/usePageBreadcrumb'
import { ref, onMounted, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import CLegalDescription from '@/components/atoms/CLegalDescription.vue'
import CCard from '@/components/molecules/CCard.vue'
import CBtn from '@/components/atoms/CBtn.vue'
import CIconCheck from '@/components/atoms/CIconCheck.svg'
import CLegalNotice from '@/components/molecules/CLegalNotice.vue'
import CLegalCard from '@/components/molecules/CLegalCard.vue'
import CPageError from '@/components/organisms/CPageError.vue'
import CPageLoader from '@/components/molecules/CPageLoader.vue'
import CTopbar from '@/components/organisms/CTopbar.vue'
import CHeading from '@/components/atoms/CHeading.vue'
import CIconBook from '@/components/atoms/CIconBook.svg'
import CIconDownload from '@/components/atoms/CIconDownload.svg'
import CPageHeader from '@/components/molecules/CPageHeader.vue'
import CTopbarBreadcrumb from '@/components/molecules/CTopbarBreadcrumb.vue'
import { buildingApi } from '@/api'
import { useBuildingStore } from '@/stores/building'
import { usePageLoader } from '@/composables/usePageLoader'
import { useFormFeedback } from '@/composables/useFormFeedback'
import type { Building } from '@/types/domain'
const { t } = useI18n()
const form = ref<Partial<Building>>({})
const feedback = useFormFeedback()
const saving = ref(false)
watch(form, () => feedback.reset(), { deep: true })
async function loadBuilding() {
  const res = await buildingApi.get()
  form.value = res.data
}
async function saveBuilding() {
  feedback.reset()
  saving.value = true
  try {
    const res = await buildingApi.update(form.value)
    useBuildingStore().set(res.data)
    feedback.setSuccess(t('common.saved'))
  } catch (e: unknown) {
    feedback.setError((e as { response?: { data?: { message?: string } } })?.response?.data?.message ?? t('common.error'))
  } finally {
    saving.value = false
  }
}
const { loading, error, reload } = usePageLoader(loadBuilding)
onMounted(reload)
const { crumbs } = usePageBreadcrumb(
  () => t('common.informations'),
  { labelKey: 'nav.groups.residence', to: { name: 'residence-keys' } },
)
</script>
<template>
  <div class="view-page">
    <CTopbar>
      <template #left>
        <CTopbarBreadcrumb
          :crumbs="crumbs"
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
          :eyebrow="t('page.eyebrows.building')"
          :title="t('common.informations')"
        >
          <p
            class="body-md"
            style="color:var(--color-on-surface-variant)"
          >
            {{ t('settings.building.subtitle') }}
          </p>
        </CPageHeader>
        <CCard>
          <CHeading
            type="card"
            class="mb-4"
          >
            {{ t('settings.building.title') }}
          </CHeading>
          <CForm
            :status="feedback.status.value"
            :message="feedback.message.value"
            :cols="2"
            @submit="saveBuilding"
          >
            <CFormInput
              v-model="form.name"
              :label="t('settings.building.name')"
            />
            <CFormInput
              v-model="form.manager_siret"
              :label="t('settings.building.siret')"
            />
            <CFormInput
              v-model="form.address_line1"
              :label="t('common.address')"
              class="flex flex-col gap-1 col-span-full"
            />
            <CFormInput
              v-model="form.postal_code"
              :label="t('common.postalCode')"
            />
            <CFormInput
              v-model="form.city"
              :label="t('common.city')"
            />
            <CFormInput
              v-model="form.shares_total"
              :label="t('settings.building.sharesTotal')"
              type="number"
              :step="1"
            />
            <CFormInput
              v-model="form.bylaws_date"
              :label="t('settings.building.bylawsDate')"
              type="date"
            />
            <template #actions>
              <CBtn
                variant="primary"
                type="submit"
                :icon="CIconCheck"
                :title="t('settings.saveChanges')"
                :loading="saving"
                :disabled="saving"
                shrink="sm"
              />
            </template>
          </CForm>
        </CCard>
        <CLegalCard>
          <CHeading
            type="card"
            class="mb-4"
          >
            {{ t('settings.building.legalData') }}
          </CHeading>
          <CLegalNotice>
            <CLegalDescription
              title="Art. 18 loi n°65-557 du 10 juillet 1965"
              :summary="t('settings.building.legalText')"
            />
          </CLegalNotice>
          <div class="flex items-center gap-3">
            <CBtn
              variant="secondary"
              :icon="CIconDownload"
              :title="t('settings.exportData')"
              disabled
            />
            <CBtn
              variant="secondary"
              :icon="CIconBook"
              :title="t('settings.downloadBylaws')"
              disabled
            />
          </div>
        </CLegalCard>
      </template>
    </div>
  </div>
</template>
