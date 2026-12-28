import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useBuildingStore } from '@/stores/building'
import type { Crumb } from '@/components/molecules/CTopbarBreadcrumb.vue'

interface Section {
  labelKey: string
  to: { name: string }
}

export function usePageBreadcrumb(
  leaf: (() => string | null | undefined) | null,
  section?: Section,
) {
  const { t } = useI18n()
  const building = useBuildingStore()

  const crumbs = computed<Crumb[]>(() => {
    const list: Crumb[] = [{ label: building.building?.name ?? '…' }]
    if (section) {
      list.push({ label: t(section.labelKey), to: section.to })
    }
    const label = leaf?.()
    if (label) {
      list.push({ label })
    }
    return list
  })

  return { crumbs }
}
