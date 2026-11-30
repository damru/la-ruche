<script lang="ts">
import { defineComponent, h, Fragment, Comment, Text } from 'vue'
import CSeparator from '@/components/atoms/CSeparator.vue'
export default defineComponent({
  name: 'CFlexGroup',
  props: {
    direction: {
      type: String as () => 'row' | 'column',
      default: 'column',
    },
    tag: {
      type: String,
      default: 'div',
    },
  },
  setup(props, { slots }) {
    return () => {
      const defaultSlot = slots.default?.() ?? []
      const flat: any[] = []
      for (const vnode of defaultSlot) {
        if (vnode.type === Fragment) {
          for (const child of (vnode.children as any[]) ?? []) {
            flat.push(child)
          }
        } else {
          flat.push(vnode)
        }
      }
      const nodes = flat.filter(
        (n) => n.type !== Comment && n.type !== Text,
      )
      const children: any[] = []
      nodes.forEach((node, i) => {
        children.push(node)
        if (i < nodes.length - 1) {
          children.push(h(CSeparator, { variant: props.direction === 'column' ? 'vertical' : 'horizontal' }))
        }
      })
      return h(
        props.tag,
        { class: ["flex", "gap-(--space-2)", `flex ${props.direction === 'column' ? 'flex-col' : 'flex-row items-center'}`] },
        children,
      )
    }
  },
})
</script>
