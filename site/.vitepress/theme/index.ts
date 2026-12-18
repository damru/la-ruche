import { h } from 'vue'
import { withBase } from 'vitepress'
import DefaultTheme from 'vitepress/theme'
import SiteEnhance from './components/SiteEnhance.vue'
import BrandMorph from './components/BrandMorph.vue'
import './custom.css'

export default {
  extends: DefaultTheme,
  Layout() {
    return h(DefaultTheme.Layout, null, {
      'layout-bottom': () => h(SiteEnhance),
      'home-hero-info-before': () =>
        h('img', {
          src: withBase('/mark.svg'),
          alt: '',
          class: 'hero-brand-mark'
        }),
      'home-hero-actions-after': () => h(BrandMorph)
    })
  }
}
