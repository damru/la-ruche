<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useData, useRoute, withBase } from 'vitepress'

const route = useRoute()
const { site } = useData()

const markSrc = withBase('/mark.svg')
const ghostMark = ref(null)
const ghostText = ref(null)
const ghostLayer = ref(null)

const DOCK_AT_PX = 40
const FLIGHT_S = 0.35

let scrollHandler = null
let stopFlight = null
let disposed = false

// Two states only, no per-pixel logic: the brand is either in the hero ('top')
// or in the navbar ('docked'); 'flying' bridges a one-shot transition in
// either direction — the effect is fully reversible.
let state = 'top'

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
  let textRect = null
  if (anchor) {
    const walker = document.createTreeWalker(anchor, NodeFilter.SHOW_TEXT)
    let node
    while ((node = walker.nextNode())) {
      if (node.textContent.trim()) {
        const range = document.createRange()
        range.selectNodeContents(node)
        textRect = range.getBoundingClientRect()
        break
      }
    }
  }
  if (!img || !textRect) return null
  return {
    img,
    textEl: anchor.querySelector('span') || anchor,
    imgRect: img.getBoundingClientRect(),
    textRect
  }
}

function heroParts() {
  const name = document.querySelector('.VPHero .name')
  const mark = document.querySelector('.hero-brand-mark')
  if (!name || !mark) return null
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

function easeOut(x) {
  return 1 - Math.pow(1 - x, 4)
}

function setLanded(landed) {
  document.documentElement.dataset.brandLanded = landed ? '1' : '0'
}

function setDocked(docked) {
  document.documentElement.dataset.brandDocked = docked ? '1' : '0'
}

// t = 0 is the hero slot, t = 1 the navbar. Both endpoints are measured live,
// so the flight stays glued to the page even while scrolling continues — the
// handover is always seamless.
function placeGhost(t) {
  const gMark = ghostMark.value
  const gText = ghostText.value
  if (!gMark || !gText) return
  const nav = navParts()
  const hero = heroParts()
  if (!nav || !hero) return
  const heroType = getComputedStyle(hero.name)
  const navType = getComputedStyle(nav.textEl)
  gMark.style.left = `${lerp(hero.markRect.left, nav.imgRect.left, t)}px`
  gMark.style.top = `${lerp(hero.markRect.top, nav.imgRect.top, t)}px`
  gMark.style.width = `${lerp(hero.markRect.width, nav.imgRect.width, t)}px`
  gText.style.left = `${lerp(hero.nameRect.left, nav.textRect.left, t)}px`
  gText.style.top = `${lerp(hero.nameRect.top, nav.textRect.top, t)}px`
  gText.style.fontSize = `${lerp(parseFloat(heroType.fontSize), parseFloat(navType.fontSize), t)}px`
  gText.style.lineHeight = `${lerp(parseFloat(heroType.lineHeight), parseFloat(navType.lineHeight), t)}px`
  gText.style.letterSpacing = `${lerp(
    heroType.letterSpacing === 'normal' ? 0 : parseFloat(heroType.letterSpacing),
    navType.letterSpacing === 'normal' ? 0 : parseFloat(navType.letterSpacing),
    t
  )}px`
  gText.style.color = `color-mix(in oklch, var(--color-primary) ${Math.round((1 - t) * 100)}%, var(--vp-c-text-1))`
}

// rAF tween (t0 -> t1) with a strong ease-out. A time-based watchdog finishes
// the flight even if rAF stalls (hidden tab), so the state machine can never
// wedge mid-flight — no animation library needed for a one-shot.
function tweenFlight(t0, t1) {
  return new Promise((resolve) => {
    let done = false
    const start = performance.now()
    const dur = FLIGHT_S * 1000
    const finish = () => {
      if (done) return
      done = true
      placeGhost(t1)
      resolve()
    }
    const step = (now) => {
      if (done) return
      const raw = Math.min(1, (now - start) / dur)
      placeGhost(lerp(t0, t1, easeOut(raw)))
      if (raw < 1) requestAnimationFrame(step)
      else finish()
    }
    stopFlight = () => {
      done = true
      resolve()
    }
    requestAnimationFrame(step)
    setTimeout(finish, dur + 120)
  })
}

async function dock() {
  state = 'flying'
  setDocked(true)
  const layer = ghostLayer.value
  if (!navParts() || !heroParts() || !ghostMark.value || !ghostText.value || !layer || reduceMotion()) {
    state = 'docked'
    setLanded(true)
    return
  }
  layer.style.display = 'block'
  placeGhost(0)
  await tweenFlight(0, 1)
  if (disposed) return
  hideGhost()
  state = 'docked'
  // The hairline only fades in once the migration is over.
  setLanded(true)
  // Scrolled back up while flying: go straight into the return flight.
  if (window.scrollY <= DOCK_AT_PX) undock()
}

async function undock() {
  state = 'flying'
  setLanded(false)
  const layer = ghostLayer.value
  if (!navParts() || !heroParts() || !ghostMark.value || !ghostText.value || !layer || reduceMotion()) {
    hideGhost()
    state = 'top'
    setDocked(false)
    return
  }
  layer.style.display = 'block'
  placeGhost(1)
  await tweenFlight(1, 0)
  if (disposed) return
  hideGhost()
  state = 'top'
  setDocked(false)
  // Scrolled down again while flying: go straight into the forward flight.
  if (window.scrollY > DOCK_AT_PX) dock()
}

function hideGhost() {
  const layer = ghostLayer.value
  if (layer) layer.style.display = 'none'
}

function onScroll() {
  if (state === 'top' && window.scrollY > DOCK_AT_PX) dock()
  else if (state === 'docked' && window.scrollY <= DOCK_AT_PX) undock()
}

function arm() {
  const home = isHome()
  document.documentElement.dataset.brandMorph = home ? 'on' : 'off'
  if (home) {
    // Sync with a restored scroll position (reload, back/forward): no flight,
    // the inline head script has already painted the right state.
    state = window.scrollY > DOCK_AT_PX ? 'docked' : 'top'
    setDocked(state === 'docked')
    setLanded(state === 'docked')
  } else {
    undock()
    // No morph on doc pages: the navbar brand is static, hairline always on.
    setLanded(true)
  }
}

onMounted(() => {
  scrollHandler = onScroll
  window.addEventListener('scroll', scrollHandler, { passive: true })
  watch(
    () => route.path,
    () => {
      undock()
      arm()
    }
  )
  arm()
})

onBeforeUnmount(() => {
  disposed = true
  window.removeEventListener('scroll', scrollHandler)
  stopFlight?.()
  hideGhost()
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
