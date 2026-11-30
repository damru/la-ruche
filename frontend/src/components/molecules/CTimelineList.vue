<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useFormatters } from '@/composables/useFormatters'
import CBadge from '@/components/atoms/CBadge.vue'
import CCard from '@/components/molecules/CCard.vue'
import CIconCheckCircle from '@/components/atoms/CIconCheckCircle.svg'
import CIconBan from '@/components/atoms/CIconBan.svg'
import CIconDot from '@/components/atoms/CIconDot.svg'
import CIconEdit from '@/components/atoms/CIconEdit.svg'
import CIconFile from '@/components/atoms/CIconFile.svg'
import CIconLink from '@/components/atoms/CIconLink.svg'
import CIconMessageSquare from '@/components/atoms/CIconMessageSquare.svg'
import CIconPlus from '@/components/atoms/CIconPlus.svg'
import CIconRefresh from '@/components/atoms/CIconRefresh.svg'
import CIconTrash from '@/components/atoms/CIconTrash.svg'
import CIconUser from '@/components/atoms/CIconUser.svg'
import CIconWrench from '@/components/atoms/CIconWrench.svg'
import CIconFileMinus from '@/components/atoms/CIconFileMinus.svg'
import type { ActivityAction, TimelineEvent } from '@/types/domain'
const props = withDefaults(defineProps<{
  events: TimelineEvent[]
  linkTasks?: boolean
  currentTaskId?: string
  currentReportId?: string
}>(), { linkTasks: true, currentTaskId: undefined, currentReportId: undefined })
const { t, te } = useI18n()
const { formatDate } = useFormatters()
interface ActionStyle {
  icon: typeof CIconPlus
  dot: string
}
const ACTION_STYLES: Record<ActivityAction, ActionStyle> = {
  created: { icon: CIconPlus, dot: 'bg-primary' },
  status_changed: { icon: CIconRefresh, dot: 'bg-on-surface-variant' },
  photo_added: { icon: CIconFile, dot: 'bg-on-surface-variant' },
  converted_to_task: { icon: CIconLink, dot: 'bg-primary' },
  assignee_changed: { icon: CIconUser, dot: 'bg-warning' },
  contractor_assigned: { icon: CIconWrench, dot: 'bg-warning' },
  vendor_link_generated: { icon: CIconLink, dot: 'bg-on-surface-variant' },
  document_uploaded: { icon: CIconFile, dot: 'bg-on-surface-variant' },
  vendor_submission_received: { icon: CIconWrench, dot: 'bg-warning' },
  closed: { icon: CIconCheckCircle, dot: 'bg-success' },
  updated: { icon: CIconEdit, dot: 'bg-on-surface-variant' },
  deleted: { icon: CIconTrash, dot: 'bg-error' },
  comment_added: { icon: CIconMessageSquare, dot: 'bg-on-surface-variant' },
  document_detached: { icon: CIconFileMinus, dot: 'bg-on-surface-variant' },
  link_revoked: { icon: CIconBan, dot: 'bg-on-surface-variant' },
}
const FALLBACK_STYLE: ActionStyle = { icon: CIconDot, dot: 'bg-outline' }
const ENTITY_SCOPED_ACTIONS: ReadonlySet<ActivityAction> = new Set(['created', 'deleted'])
function styleFor(action: string): ActionStyle {
  return ACTION_STYLES[action as ActivityAction] ?? FALLBACK_STYLE
}
function label(event: TimelineEvent): string {
  if (ENTITY_SCOPED_ACTIONS.has(event.action)) {
    return t(`timeline.actions.${event.action}.${event.entity_type}`)
  }
  const key = `timeline.actions.${event.action}`
  return te(key) ? t(key) : t('timeline.actions.unknown', { action: event.action })
}
function statusLabel(entityType: string, status: unknown): string {
  if (typeof status !== 'string') return ''
  const key = entityType === 'report' ? `reports.statuses.${status}` : `tasks.statuses.${status}`
  return t(key)
}
function payloadText(event: TimelineEvent): string | null {
  const payload = event.payload
  if (!payload) return null
  switch (event.action) {
    case 'status_changed': {
      const from = statusLabel(event.entity_type, payload.old_status)
      const to = statusLabel(event.entity_type, payload.new_status)
      return t('timeline.detail.statusTransition', { old: from, new: to })
    }
    case 'contractor_assigned':
      return typeof payload.contractor_name === 'string' ? payload.contractor_name : null
    case 'document_uploaded':
    case 'photo_added':
      return typeof payload.file_name === 'string' ? payload.file_name : null
    case 'vendor_link_generated':
      return typeof payload.expires_at === 'string'
        ? t('timeline.detail.expires', { date: formatDate(payload.expires_at) })
        : null
    case 'created':
      return payload.source_report_id ? t('timeline.detail.fromReport') : null
    case 'updated': {
      const changes: string[] = []
      if (typeof payload.new_title === 'string' && typeof payload.old_title === 'string') {
        changes.push(t('timeline.detail.titleChange', { old: payload.old_title, new: payload.new_title }))
      }
      if (typeof payload.new_description === 'string') changes.push(t('timeline.detail.descriptionChanged'))
      if (typeof payload.new_unit_id === 'string') changes.push(t('timeline.detail.unitChanged'))
      return changes.length > 0 ? changes.join(' · ') : null
    }
    default:
      return null
  }
}
function actorLabel(event: TimelineEvent): string | null {
  if (event.actor_name) return event.actor_name
  if (event.action === 'vendor_submission_received') return t('timeline.actorExternalVendor')
  return null
}
interface ConversionLink {
  name: 'task-detail' | 'report-detail'
  params: { id: string }
  label: string
}
function conversionLink(event: TimelineEvent): ConversionLink | null {
  if (event.action !== 'converted_to_task') return null
  if (props.currentTaskId) {
    return {
      name: 'report-detail',
      params: { id: event.entity_id },
      label: t('timeline.reportLink'),
    }
  }
  const taskId = event.payload?.task_id
  if (!props.linkTasks || typeof taskId !== 'string') return null
  return {
    name: 'task-detail',
    params: { id: taskId },
    label: t('timeline.conversionLink'),
  }
}
const rows = computed(() =>
  props.events
    .filter(event => !(event.entity_type === 'task'
      && event.action === 'created'
      && event.payload?.source_report_id))
    .reverse()
    .map(event => ({
      event,
      style: styleFor(event.action),
      label: label(event),
      detail: payloadText(event),
      actor: actorLabel(event),
      link: conversionLink(event),
    })))
</script>
<template>
  <ol class="flex flex-col m-0 p-0 list-none">
    <li
      v-for="(row, index) in rows"
      :key="row.event.id"
      class="flex gap-3"
    >
      <div class="flex flex-col items-center shrink-0">
        <div :class="['size-8 rounded-full grid place-items-center text-on-primary z-10 mt-1', row.style.dot, { 'ring-2 ring-primary/20': row.event.action === 'converted_to_task' }]">
          <component
            :is="row.style.icon"
            class="size-4"
          />
        </div>
        <div
          v-if="index < rows.length - 1"
          class="w-0.5 flex-1 bg-outline-variant"
        ></div>
      </div>
      <CCard
        :level="3"
        :class="['flex-1 mb-3', { 'tone--primary border border-primary/30': row.event.action === 'converted_to_task' }]"
      >
        <div class="flex items-start justify-between gap-3">
          <div class="flex flex-col gap-1 min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <span class="text-sm font-medium text-on-surface">{{ row.label }}</span>
              <CBadge
                v-if="row.event.entity_type === 'report'"
                variant="default"
                :title="t('timeline.reportBadge')"
              >
                {{ t('timeline.reportBadge') }}
              </CBadge>
            </div>
            <span
              v-if="row.detail"
              class="text-xs text-on-surface-variant"
            >
              {{ row.detail }}
            </span>
            <span
              v-if="row.actor"
              class="text-2xs text-on-surface-variant"
            >
              {{ row.actor }}
            </span>
          </div>
          <div class="flex flex-col items-end gap-1 shrink-0">
            <span class="text-xs text-on-surface-variant whitespace-nowrap">
              {{ formatDate(row.event.created_at, 'datetime') }}
            </span>
            <RouterLink
              v-if="row.link"
              :to="{ name: row.link.name, params: row.link.params }"
              class="text-xs font-medium text-primary hover:underline"
            >
              {{ row.link.label }}
            </RouterLink>
          </div>
        </div>
      </CCard>
    </li>
  </ol>
</template>
