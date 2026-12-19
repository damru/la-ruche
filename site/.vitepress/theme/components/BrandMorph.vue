<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useData, useRoute, withBase } from 'vitepress'
import { scroll as motionScroll } from 'motion'

/**
 * Brand morph, home page only: the hero brand (mark + wordmark) is scrubbed
 * into the navbar slot as the hero scrolls away, then hands over to the navbar
 * brand. The component owns none of the markup it writes to — hero and navbar
 * belong to the theme — so every element it touches is registered and handed
 * back on unmount. Reduced motion swaps instead of flying, and follows the
 * preference when it flips mid-session.
 */
const route = useRoute()
const { site } = useData()

const markSrc = withBase('/mark.svg')
const ghostMark = ref(null)
const ghostText = ref(null)
const ghostLayer = ref(null)

const FLIGHT_DISTANCE_PX = 300

let resizeHandler = null
let motionQuery = null
let motionHandler = null
let stopMotionScroll = null
let disposed = false
let typeCache = null

const touched = new Set()

function isHome() {
  const base = site.value.base
  let path = route.path.startsWith(base) ? route.path.slice(base.length) : route.path
  path = path.replace(/\/+$/, '').replace(/index\.html$/, '')
  return path === ''
}

/** The navbar brand elements and their live rects; null while the theme has not rendered them. */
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

/** The hero brand elements and their live rects, read on every frame because they scroll with the page. */
function heroParts() {
  const name = document.querySelector('.VPHero .name')
  const mark = document.querySelector('.hero-brand-mark')
  if (!name || !mark) return null
  // The name element is padded to make room for the mark: measure the text
  // itself (Range), not the padded border box, or the ghost would start on
  // top of the mark.
  let textRect = null
  const walker = document.createTreeWalker(name, NodeFilter.SHOW_TEXT)
  let node
  while ((node = walker.nextNode())) {
    if (node.textContent.trim()) {
      const range = document.createRange()
      range.selectNodeContents(node)
      textRect = range.getBoundingClientRect()
      break
    }
  }
  if (!textRect) textRect = name.getBoundingClientRect()
  return { name, mark, nameRect: textRect, markRect: mark.getBoundingClientRect() }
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

/** Eased flight position, the handover threshold, and whether the ghost is in the air. */
function progress() {
  const y = window.scrollY
  const done = y >= FLIGHT_DISTANCE_PX
  return { t: ease(clamp01(y / FLIGHT_DISTANCE_PX)), done, flying: y > 0 && !done }
}

/** Reduced motion: the brand is either in the hero or in the navbar, never in between. */
function handOver(nav, hero, done) {
  setVisible(nav.img, done)
  setVisible(nav.textEl, done)
  hideGhost()
  setVisible(hero.mark, !done)
  setVisible(hero.name, !done)
}

/** One visible copy at a time: past the first scroll pixel the ghost replaces the originals and glides into the navbar slot. */
function fly(nav, hero, { t, done, flying }) {
  setVisible(hero.mark, !flying)
  setVisible(hero.name, !flying)
  setVisible(nav.img, done)
  setVisible(nav.textEl, done)

  const layer = ghostLayer.value
  if (!layer) return
  layer.style.display = flying ? 'block' : 'none'
  if (!flying) return

  const mark = ghostMark.value
  const text = ghostText.value
  if (!mark || !text) return

  const type = typeCache || measureType()
  if (!type) return

  // The hero keeps scrolling up: clamp each departure to the navbar line, or
  // an unclamped from-position would carry the ghost past its landing spot
  // (up, then back down). Plain objects — a DOMRect spread copies nothing
  // (its geometry lives on the prototype), which silently broke left/width.
  const fromMark = {
    left: hero.markRect.left,
    top: Math.max(hero.markRect.top, nav.imgRect.top),
    width: hero.markRect.width
  }
  const fromText = {
    left: hero.nameRect.left,
    top: Math.max(hero.nameRect.top, nav.textRect.top)
  }
  placeMark(mark, fromMark, nav.imgRect, t)
  placeText(text, fromText, nav.textRect, type, t)
}

/** Interpolates the mark between its hero rect and the navbar slot. */
function placeMark(el, from, to, t) {
  el.style.left = `${lerp(from.left, to.left, t)}px`
  el.style.top = `${lerp(from.top, to.top, t)}px`
  el.style.width = `${lerp(from.width, to.width, t)}px`
}

/** Interpolates the wordmark: position, size, and the hero-to-navbar colour mix. */
function placeText(el, from, to, type, t) {
  el.style.left = `${lerp(from.left, to.left, t)}px`
  el.style.top = `${lerp(from.top, to.top, t)}px`
  el.style.fontSize = `${lerp(type.from, type.to, t)}px`
  const mix = Math.round((1 - t) * 100)
  el.style.color = `color-mix(in oklch, var(--color-primary) ${mix}%, var(--vp-c-text-1))`
}

function update() {
  if (!armed()) return

  const nav = navParts()
  const hero = heroParts()
  if (!nav || !hero) return

  const state = progress()
  if (motionQuery && motionQuery.matches) handOver(nav, hero, state.done)
  else fly(nav, hero, state)
}

/** Motion scrubs the callback to the scrollbar (rAF-batched, ScrollTimeline-accelerated where supported). */
function startScrollDriver() {
  if (stopMotionScroll) return
  stopMotionScroll = motionScroll(() => update())
}

function stopScrollDriver() {
  if (typeof stopMotionScroll === 'function') {
    stopMotionScroll()
    stopMotionScroll = null
  }
}

/** Resolves the mode for the current route and paints the first frame once the home page is rendered. */
function arm() {
  const home = isHome()
  document.documentElement.dataset.brandMorph = home ? 'on' : 'off'
  if (home) {
    startScrollDriver()
    nextTick(() => update())
  } else {
    stopScrollDriver()
  }
}

function armed() {
  return document.documentElement.dataset.brandMorph === 'on'
}

/** Writes visibility through the registry, so release() can hand the theme's elements back as it found them. */
function setVisible(el, visible) {
  if (!el) return
  touched.add(el)
  el.style.visibility = visible ? 'visible' : 'hidden'
}

/** Undoes every write this component made on elements it does not own. */
function release() {
  for (const el of touched) el.style.visibility = ''
  touched.clear()
  hideGhost()
}

function hideGhost() {
  const layer = ghostLayer.value
  if (layer) layer.style.display = 'none'
}

/**
 * Caches the two font sizes. They do not depend on scroll, and reading them per
 * frame forces a style recalculation right after that frame's writes.
 */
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

/**
 * The preference is read from the live query on every frame, so a flip is honoured on the
 * next scroll even when `change` never arrives; this listener only repaints it immediately.
 */
function watchMotionPreference() {
  motionQuery = window.matchMedia('(prefers-reduced-motion: reduce)')
  motionHandler = () => {
    if (!armed()) return
    release()
    update()
  }
  motionQuery.addEventListener?.('change', motionHandler)
}

/** The hero and navbar font sizes are final only once the webfonts settle. */
function measureWhenFontsSettle() {
  document.fonts?.ready.then(() => {
    if (disposed) return
    measureType()
    update()
  })
}

onMounted(() => {
  resizeHandler = () => {
    measureType()
    update()
  }
  window.addEventListener('resize', resizeHandler)
  watchMotionPreference()
  measureWhenFontsSettle()
  watch(
    () => route.path,
    () => {
      release()
      document.documentElement.dataset.brandMorph = 'off'
      stopScrollDriver()
      arm()
    }
  )
  arm()
})

onBeforeUnmount(() => {
  disposed = true
  window.removeEventListener('resize', resizeHandler)
  motionQuery?.removeEventListener?.('change', motionHandler)
  stopScrollDriver()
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
