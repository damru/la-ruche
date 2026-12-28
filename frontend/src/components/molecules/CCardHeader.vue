<script setup lang="ts">
withDefaults(defineProps<{
  withIcon?: boolean
  chipsPosition?: 'below' | 'above'
}>(), {
  withIcon: false,
  chipsPosition: 'below',
})
</script>

<template>
  <div class="flex flex-col gap-2 min-w-0">
    <div
      v-if="$slots.chips && chipsPosition === 'above'"
      class="flex flex-wrap items-center gap-x-2 gap-y-1 min-w-0 text-xs"
    >
      <slot name="chips"></slot>
    </div>
    <div class="flex items-start gap-3 min-w-0">
      <div
        v-if="withIcon"
        class="shrink-0"
      >
        <slot name="icon"></slot>
      </div>
      <div class="flex flex-col gap-1 flex-1 min-w-0">
        <div class="min-w-0">
          <slot></slot>
        </div>
        <div
          v-if="$slots.chips && chipsPosition === 'below'"
          class="flex flex-wrap items-center gap-x-2 gap-y-1 min-w-0 text-xs"
        >
          <slot name="chips"></slot>
        </div>
      </div>
    </div>
  </div>
</template>
