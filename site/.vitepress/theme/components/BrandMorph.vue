<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useData, useRoute, withBase } from 'vitepress'
import { animate } from 'motion'

const route = useRoute()
const { site } = useData()

const markSrc = withBase('/mark.svg')
const ghostMark = ref(null)
const ghostText = ref(null)
const ghostLayer = ref(null)

const DOCK_AT_PX = 40
const FLIGHT_S = 0.35
const FLIGHT_EASE = [0.22, 1, 0.36, 1]

let scrollHandler = null
let stopFlight = null

// Two states only, no per-pixel logic: the brand is either in the hero ('top')
// or in the navbar ('docked'); 'flying' bridges the one-shot transition.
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
  const anchorEl = anchor
  return {
    img,
    textEl: anchor.querySelector('span') || anchorEl,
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

function setLanded(landed) {
  document.documentElement.dataset.brandLanded = landed ? '1' : '0'
}

function setDocked(docked) {
  document.documentElement.dataset.brandDocked = docked ? '1' : '0'
}

async function dock() {
  state = 'flying'
  setDocked(true)
  const nav = navParts()
  const hero = heroParts()
  const gMark = ghostMark.value
  const gText = ghostText.value
  const layer = ghostLayer.value
  if (!nav || !hero || !gMark || !gText || !layer || reduceMotion()) {
    state = 'docked'
    setLanded(true)
    return
  }

  const heroType = getComputedStyle(hero.name)
  const navType = getComputedStyle(nav.textEl)
  gMark.style.left = `${hero.markRect.left}px`
  gMark.style.top = `${hero.markRect.top}px`
  gMark.style.width = `${hero.markRect.width}px`
  gText.style.left = `${hero.nameRect.left}px`
  gText.style.top = `${hero.nameRect.top}px`
  gText.style.fontSize = heroType.fontSize
  gText.style.lineHeight = heroType.lineHeight
  gText.style.letterSpacing = heroType.letterSpacing
  gText.style.color = 'var(--color-primary)'
  layer.style.display = 'block'

  const markAnim = animate(
    gMark,
    {
      left: `${nav.imgRect.left}px`,
      top: `${nav.imgRect.top}px`,
      width: `${nav.imgRect.width}px`
    },
    { duration: FLIGHT_S, ease: FLIGHT_EASE }
  )
  const textAnim = animate(
    gText,
    {
      left: `${nav.textRect.left}px`,
      top: `${nav.textRect.top}px`,
      fontSize: navType.fontSize,
      lineHeight: navType.lineHeight,
      letterSpacing: navType.letterSpacing === 'normal' ? '0px' : navType.letterSpacing,
      color: 'var(--vp-c-text-1)'
    },
    { duration: FLIGHT_S, ease: FLIGHT_EASE }
  )
  stopFlight = () => {
    markAnim.stop()
    textAnim.stop()
  }
  await Promise.all([markAnim, textAnim]).catch(() => {})
  stopFlight = null

  state = 'docked'
  layer.style.display = 'none'
  // The hairline only fades in once the migration is over.
  setLanded(true)
}

function undock() {
  stopFlight?.()
  stopFlight = null
  hideGhost()
  state = 'top'
  setDocked(false)
  setLanded(false)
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
    // Restore the state matching the restored scroll position (back/forward).
    onScroll()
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
  window.removeEventListener('scroll', scrollHandler)
  undock()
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
