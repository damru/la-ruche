<script setup lang="ts">
import { Separator } from 'radix-vue';
/** Separator atom.
 *  - horizontal (default): small circular dot — use between inline/meta items
 *  - vertical: full-width rule — use between stacked sections
 */
withDefaults(defineProps<{
  variant?: 'horizontal' | 'vertical'
}>(), {
  variant: 'horizontal',
})
</script>
<template>
  <Separator
    :class="{
      'c-separator--horizontal': variant === 'horizontal',
      'c-separator--vertical': variant === 'vertical',
    }"
    :decorative="true"
    :orientation="variant"
  />
</template>
<style scoped>
.c-separator--horizontal {
  width: var(--space-1);
  height: var(--space-1);
  border-radius: var(--radius-full);
  background: var(--color-outline);
}
.c-separator--vertical {
  border-bottom: 1px solid var(--color-outline-light);
}
</style>
