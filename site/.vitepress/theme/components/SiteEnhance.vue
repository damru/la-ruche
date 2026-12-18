<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vitepress'

// One enhancement component for the whole site:
// - scroll reveal: sections fade and rise in while on screen, fade out when fully left
// - lightbox: screenshots open in a dialog on click
const lightboxSrc = ref('')
const lightbox = ref(null)
let clickHandler = null
let scrollHandler = null
const route = useRoute()

function update() {
  const vh = window.innerHeight
  document.querySelectorAll('.section-reveal').forEach((el) => {
    const rect = el.getBoundingClientRect()
    const visible = rect.top < vh * 0.92 && rect.bottom > vh * 0.08
    el.classList.toggle('in-view', visible)
  })
}

function armSections() {
  document.querySelectorAll('.section-reveal').forEach((el) => {
    el.classList.add('reveal-armed')
  })
  update()
}

function onClick(event) {
  const img = event.target.closest('.shot-grid img')
  if (!img) return
  lightboxSrc.value = img.currentSrc || img.src
  lightbox.value?.showModal()
}

onMounted(() => {
  armSections()
  clickHandler = onClick
  scrollHandler = update
  document.addEventListener('click', clickHandler)
  window.addEventListener('scroll', scrollHandler, { passive: true })
  window.addEventListener('resize', scrollHandler, { passive: true })
})

watch(
  () => route.path,
  () => armSections()
)

onBeforeUnmount(() => {
  document.removeEventListener('click', clickHandler)
  window.removeEventListener('scroll', scrollHandler)
  window.removeEventListener('resize', scrollHandler)
})
</script>

<template>
  <teleport to="body">
    <dialog ref="lightbox" class="site-lightbox" @click="lightbox.close()">
      <img v-if="lightboxSrc" :src="lightboxSrc" alt="" />
    </dialog>
  </teleport>
</template>
