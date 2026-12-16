'use client'

// True when glass must be opaque: reduced transparency, more contrast, no backdrop-filter, or <html data-lg-solid>
// (a setting of the app, for browsers without prefers-reduced-transparency). Skill q-design:liquid-glass, original code.
// Pass the answer to the documented `tint` prop, never edit the component files:
//   const solid = useSolidGlass()
//   <GlassCard tint={solid ? 1 : 0.75}>...</GlassCard>

import { useSyncExternalStore } from 'react'

const QUERIES = ['(prefers-reduced-transparency: reduce)', '(prefers-contrast: more)', '(forced-colors: active)']

function subscribe(changed: () => void) {
  const lists = QUERIES.map((query) => window.matchMedia(query))
  lists.forEach((list) => list.addEventListener('change', changed))
  const observer = new MutationObserver(changed)
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-lg-solid'] })
  return () => {
    lists.forEach((list) => list.removeEventListener('change', changed))
    observer.disconnect()
  }
}

const blurs = () => CSS.supports('backdrop-filter', 'blur(1px)') || CSS.supports('-webkit-backdrop-filter', 'blur(1px)')

const read = () =>
  document.documentElement.hasAttribute('data-lg-solid') || !blurs() || QUERIES.some((query) => window.matchMedia(query).matches)

// On the server the answer is "solid": the first paint is always readable.
export const useSolidGlass = () => useSyncExternalStore(subscribe, read, () => true)
