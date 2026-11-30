import { ref } from 'vue'

export interface ConfirmOptions {
  title: string
  message: string

  confirmLabel?: string

  variant?: 'danger' | 'primary'
}

interface ConfirmState extends ConfirmOptions {
  resolve: (confirmed: boolean) => void
}

const state = ref<ConfirmState | null>(null)


function confirm(options: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    state.value = { ...options, resolve }
  })
}

function respond(confirmed: boolean) {
  state.value?.resolve(confirmed)
  state.value = null
}

export function useConfirm() {
  return { confirm, respond, state }
}
