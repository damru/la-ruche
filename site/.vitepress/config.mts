import { defineConfig } from 'vitepress'

export default defineConfig({
  lang: 'fr-FR',
  title: 'La Ruche',
  description:
    'Application web open source de gestion de copropriété participative, pour les syndics bénévoles et les conseils syndicaux.',
  base: '/la-ruche/',
  head: [
    [
      'link',
      {
        rel: 'icon',
        type: 'image/svg+xml',
        href: '/la-ruche/mark.svg'
      }
    ],
    [
      'link',
      {
        rel: 'preconnect',
        href: 'https://fonts.googleapis.com'
      }
    ],
    [
      'link',
      {
        rel: 'preconnect',
        href: 'https://fonts.gstatic.com',
        crossorigin: ''
      }
    ],
    [
      'link',
      {
        rel: 'stylesheet',
        href: 'https://fonts.googleapis.com/css2?family=Fraunces:ital,opsz,wght@0,9..144,100..900;1,9..144,100..900&family=DM+Sans:ital,opsz,wght@0,9..40,300..500;1,9..40,300..400&family=JetBrains+Mono:wght@400;500&display=swap'
      }
    ]
  ],
  themeConfig: {
    logo: { src: '/mark.svg', width: 24, height: 24 },
    outline: {
      label: 'Sur cette page'
    },
    nav: [
      { text: 'Parcours', link: '/#parcours' },
      { text: 'Fonctionnalités', link: '/#fonctionnalites' },
      { text: 'Captures', link: '/#captures' },
      { text: 'Licence', link: '/#legal' },
      { text: 'Doc technique', link: '/technique' },
    ],
    socialLinks: [
      { icon: 'github', link: 'https://github.com/damru/la-ruche' }
    ],
    footer: {
      message: 'La Ruche, application open source de gestion de copropriété.',
      copyright: 'AGPL-3.0, ou licence commerciale'
    }
  }
})
