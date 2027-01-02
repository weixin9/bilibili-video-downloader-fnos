<script setup lang="ts">
type Color =
  | 'red'
  | 'orange'
  | 'amber'
  | 'yellow'
  | 'lime'
  | 'green'
  | 'emerald'
  | 'teal'
  | 'cyan'
  | 'sky'
  | 'blue'
  | 'indigo'
  | 'violet'
  | 'purple'
  | 'fuchsia'
  | 'pink'
  | 'rose'
  | 'slate'
  | 'gray'
  | 'zinc'
  | 'neutral'
  | 'stone'

defineProps<{
  color: Color
}>()

const colorClasses: Record<Color, string> = {
  red: 'bg-red-1 text-red-8 dark:bg-red-500/20 dark:text-red-300',
  orange: 'bg-orange-1 text-orange-8 dark:bg-orange-500/20 dark:text-orange-300',
  amber: 'bg-amber-1 text-amber-8 dark:bg-amber-500/20 dark:text-amber-300',
  yellow: 'bg-yellow-1 text-yellow-8 dark:bg-yellow-500/20 dark:text-yellow-300',
  lime: 'bg-lime-1 text-lime-8 dark:bg-lime-500/20 dark:text-lime-300',
  green: 'bg-green-1 text-green-8 dark:bg-green-500/20 dark:text-green-300',
  emerald: 'bg-emerald-1 text-emerald-8 dark:bg-emerald-500/20 dark:text-emerald-300',
  teal: 'bg-teal-1 text-teal-8 dark:bg-teal-500/20 dark:text-teal-300',
  cyan: 'bg-cyan-1 text-cyan-8 dark:bg-cyan-500/20 dark:text-cyan-300',
  sky: 'bg-sky-1 text-sky-8 dark:bg-sky-500/20 dark:text-sky-300',
  blue: 'bg-blue-1 text-blue-8 border-blue-6/50 dark:bg-blue-500/20 dark:text-blue-300',
  indigo: 'bg-indigo-1 text-indigo-8 dark:bg-indigo-500/20 dark:text-indigo-300',
  violet: 'bg-violet-1 text-violet-8 dark:bg-violet-500/25 dark:text-violet-300',
  purple: 'bg-purple-1 text-purple-8 dark:bg-purple-500/20 dark:text-purple-300',
  fuchsia: 'bg-fuchsia-1 text-fuchsia-8 dark:bg-fuchsia-500/20 dark:text-fuchsia-300',
  pink: 'bg-pink-1 text-pink-8 dark:bg-pink-500/20 dark:text-pink-300',
  rose: 'bg-rose-1 text-rose-8 dark:bg-rose-500/20 dark:text-rose-300',
  slate: 'bg-slate-1 text-slate-8 dark:bg-slate-500/20 dark:text-slate-300',
  gray: 'bg-gray-1 text-gray-8 dark:bg-gray-500/20 dark:text-gray-300',
  zinc: 'bg-zinc-1 text-zinc-8 dark:bg-zinc-500/20 dark:text-zinc-300',
  neutral: 'bg-neutral-1 text-neutral-8 dark:bg-neutral-500/20 dark:text-neutral-300',
  stone: 'bg-stone-1 text-stone-8 dark:bg-stone-500/20 dark:text-stone-300',
}
</script>

<template>
  <span :class="`px-2 rounded-sm ${colorClasses[color]}`">
    <slot />
  </span>
</template>
