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

  // Le premier segment lit le store de bâtiment : sans cette amorce, les vues
  // qui ne le chargent pas elles-mêmes affichent le placeholder « … » en dur,
  // même quand la place est disponible pour le nom complet.
  if (!building.building) {
    void building.fetch().catch(() => {})
  }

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
