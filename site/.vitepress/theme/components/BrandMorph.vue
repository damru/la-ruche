<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useData, useRoute, withBase } from 'vitepress'

// Brand morph (home only): the hero brand (mark + wordmark) flies into the
// navbar slot as the hero scrolls away. Scrubbed by scroll position — every
// frame recomputes live rects, so the flight tracks the hero exactly. The
// navbar brand (config logo + title) is the landing probe, hidden while the
// ghost flies; at progress 1 the ghost hands over to it. Reduced motion
// swaps instantly instead of flying.

const route = useRoute()
const { site } = useData()

const markSrc = withBase('/mark.svg')
const ghostMark = ref(null)
const ghostText = ref(null)
const ghostLayer = ref(null)

let scrollHandler = null
let resizeHandler = null
let motionQuery = null
let motionHandler = null
let raf = 0
let mode = 'fly' // 'fly' | 'swap'
let disposed = false

// Elements of the default theme this component writes to. It does not own
// them: unmounting must hand their visibility back, or the navbar brand stays
// hidden on the next page (SPA navigation mid-flight).
const touched = new Set()

// Font sizes do not depend on scroll. Reading them per frame forces a style
// recalculation right after the writes of the same frame, so measure once per
// resize (and once the webfonts have settled) and interpolate from the cache.
let typeCache = null

const reduceMotion = () =>
  window.matchMedia('(prefers-reduced-motion: reduce)').matches

function isHome() {
  const base = site.value.base
  let path = route.path.startsWith(base) ? route.path.slice(base.length) : route.path
  path = path.replace(/\/+$/, '').replace(/index\.html$/, '')
  return path === ''
}

function navParts() {
  const title = document.querySelector('.VPNavBarTitle')
  if (!title) return null
  const img = title.querySelector('img')
  const anchor = title.querySelector('a')
  let textEl = null
  let textRect = null
  if (anchor) {
    const walker = document.createTreeWalker(anchor, NodeFilter.SHOW_TEXT)
    let node
    while ((node = walker.nextNode())) {
      if (node.textContent.trim()) {
        textEl = node.parentElement
        const range = document.createRange()
        range.selectNodeContents(node)
        textRect = range.getBoundingClientRect()
        break
      }
    }
  }
  if (!img || !textEl || !textRect) return null
  return { img, textEl, imgRect: img.getBoundingClientRect(), textRect }
}

function heroParts() {
  const name = document.querySelector('.VPHero .name')
  const mark = document.querySelector('.hero-brand-mark')
  if (!name || !mark) return null
  return { name, mark, nameRect: name.getBoundingClientRect(), markRect: mark.getBoundingClientRect() }
}

function lerp(a, b, t) {
  return a + (b - a) * t
}

function ease(t) {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2
}

function clamp01(t) {
  return Math.min(1, Math.max(0, t))
}

function update() {
  raf = 0
  if (!armed()) return

  const nav = navParts()
  const hero = heroParts()
  if (!nav || !hero) return

  // The blend is driven by scroll distance (BLEND pixels): the ghost tracks
  // the hero wordmark live (it scrolls with the page) and glides into the
  // navbar slot over that distance — never above the viewport top, because
  // the hero position it lerps from is overtaken by the easing.
  const BLEND = 300
  const t = ease(clamp01(window.scrollY / BLEND))
  const done = window.scrollY >= BLEND
  const flying = window.scrollY > 0 && !done

  if (mode === 'swap') {
    // reduced motion: instant handover, no flight
    setVisible(nav.img, done)
    setVisible(nav.textEl, done)
    const layer = ghostLayer.value
    if (layer) layer.style.display = 'none'
    setVisible(hero.mark, !done)
    setVisible(hero.name, !done)
    return
  }

  // Exactly one visible copy at any time: past the first scroll pixel the
  // ghost replaces the originals (same position, so the swap is seamless).
  setVisible(hero.mark, !flying)
  setVisible(hero.name, !flying)
  setVisible(nav.img, done)
  setVisible(nav.textEl, done)

  const layer = ghostLayer.value
  if (!layer) return
  layer.style.display = flying ? 'block' : 'none'
  if (!flying) return

  const gMark = ghostMark.value
  const gText = ghostText.value
  if (!gMark || !gText) return

  gMark.style.left = `${lerp(hero.markRect.left, nav.imgRect.left, t)}px`
  gMark.style.top = `${lerp(hero.markRect.top, nav.imgRect.top, t)}px`
  gMark.style.width = `${lerp(hero.markRect.width, nav.imgRect.width, t)}px`

  const type = typeCache || measureType()
  if (!type) return
  const { from: fromFs, to: toFs } = type
  gText.style.left = `${lerp(hero.nameRect.left, nav.textRect.left, t)}px`
  gText.style.top = `${lerp(hero.nameRect.top, nav.textRect.top, t)}px`
  gText.style.fontSize = `${lerp(fromFs, toFs, t)}px`
  const mix = Math.round((1 - t) * 100)
  gText.style.color = `color-mix(in oklch, var(--color-primary) ${mix}%, var(--vp-c-text-1))`
}

function scheduleUpdate() {
  if (!raf) raf = requestAnimationFrame(update)
}

function arm() {
  const home = isHome()
  document.documentElement.dataset.brandMorph = home ? 'on' : 'off'
  mode = reduceMotion() ? 'swap' : 'fly'
  if (home) {
    nextTick(() => update())
  }
}

function armed() {
  return document.documentElement.dataset.brandMorph === 'on'
}

function setVisible(el, visible) {
  if (!el) return
  touched.add(el)
  el.style.visibility = visible ? 'visible' : 'hidden'
}

function release() {
  for (const el of touched) el.style.visibility = ''
  touched.clear()
  const layer = ghostLayer.value
  if (layer) layer.style.display = 'none'
}

function measureType() {
  const nav = navParts()
  const hero = heroParts()
  typeCache = null
  if (!nav || !hero) return null
  typeCache = {
    from: parseFloat(getComputedStyle(hero.name).fontSize),
    to: parseFloat(getComputedStyle(nav.textEl).fontSize)
  }
  return typeCache
}

onMounted(() => {
  scrollHandler = scheduleUpdate
  resizeHandler = () => {
    measureType()
    scheduleUpdate()
  }
  window.addEventListener('scroll', scrollHandler, { passive: true })
  window.addEventListener('resize', resizeHandler)
  // The preference can flip mid-session; re-evaluate instead of freezing the
  // mode chosen at mount.
  motionQuery = window.matchMedia('(prefers-reduced-motion: reduce)')
  motionHandler = () => {
    mode = motionQuery.matches ? 'swap' : 'fly'
    if (!armed()) return
    release()
    update()
  }
  motionQuery.addEventListener?.('change', motionHandler)
  // The hero and navbar font sizes are only final once the webfonts load.
  document.fonts?.ready.then(() => {
    if (disposed) return
    measureType()
    scheduleUpdate()
  })
  watch(
    () => route.path,
    () => {
      release()
      document.documentElement.dataset.brandMorph = 'off'
      arm()
    }
  )
  arm()
})

onBeforeUnmount(() => {
  disposed = true
  window.removeEventListener('scroll', scrollHandler)
  window.removeEventListener('resize', resizeHandler)
  motionQuery?.removeEventListener?.('change', motionHandler)
  if (raf) cancelAnimationFrame(raf)
  release()
  delete document.documentElement.dataset.brandMorph
})
</script>

<template>
  <Teleport to="body">
    <div ref="ghostLayer" class="brand-ghost" aria-hidden="true" style="display: none">
      <img ref="ghostMark" :src="markSrc" alt="" />
      <span ref="ghostText">La Ruche</span>
    </div>
  </Teleport>
</template>
