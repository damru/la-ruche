<script setup lang="ts">
import type { RouteLocationRaw } from 'vue-router'
import { useI18n } from 'vue-i18n'
import CIconChevronRight from '@/components/atoms/CIconChevronRight.svg'
export interface Crumb {
  label: string
  to?: RouteLocationRaw
}
const props = defineProps<{
  crumbs: Crumb[]
}>()
const { t } = useI18n()
const crumbKey = (crumb: Crumb) => (crumb.to ? JSON.stringify(crumb.to) : crumb.label)
// Priorité de troncature en cas de débordement : le segment bâtiment cède en
// premier (réduit à « … »), la section intermédiaire ensuite, le titre de la
// page en dernier — tronqué avec ellipsis plutôt que débordement. Les facteurs
// massifs rendent la répartition séquentielle : flexbox plafonne la réduction
// de chaque élément à sa largeur, donc les parents s'épuisent avant que le
// titre ne cède (sa part du débordement est ~0,05 %).
const crumbClass = (index: number) => [
  'truncate',
  'max-w-none',
  index === props.crumbs.length - 1
    ? 'shrink-1'
    : index === 0
      ? 'shrink-9999'
      : 'shrink-999',
]
</script>
<template>
  <nav
    class="flex items-center gap-2 min-w-0 text-on-surface-variant"
    :aria-label="t('common.breadcrumb')"
  >
    <template
      v-for="(crumb, index) in crumbs"
      :key="crumbKey(crumb)"
    >
      <CIconChevronRight
        v-if="index > 0"
        class="icon-xs shrink-0 text-outline-variant"
        aria-hidden="true"
      />
      <RouterLink
        v-if="crumb.to"
        :to="crumb.to"
        :class="crumbClass(index)"
        :aria-current="index === crumbs.length - 1 ? 'page' : undefined"
      >
        {{ crumb.label }}
      </RouterLink>
      <span
        v-else
        :class="crumbClass(index)"
        :aria-current="index === crumbs.length - 1 ? 'page' : undefined"
      >
        {{ crumb.label }}
      </span>
    </template>
  </nav>
</template>
