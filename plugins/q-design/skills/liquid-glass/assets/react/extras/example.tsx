'use client'

// Sample use of three of the four bundled components (skill q-design:liquid-glass). Text, colours and actions are placeholders.
// Glass is on the floating control layer only; the order itself stays on a solid panel.

import { GlassBadge } from '@/components/liquid-glass/glass-badge'
import { GlassCard } from '@/components/liquid-glass/glass-card'
import { GlassSlideToConfirm } from '@/components/liquid-glass/glass-slide-to-confirm'
import { useSolidGlass } from '@/components/use-solid-glass'

type Props = { photo: string; save: () => void; send: () => Promise<unknown> }

export function FloatingOrder({ photo, save, send }: Props) {
  const solid = useSolidGlass()
  return (
    <section>
      {/* The card is placed against the photo only, so it never covers the panel below. */}
      <div className="relative">
        <img src={photo} alt="" className="h-96 w-full object-cover" />

        {/* Floats over the photo: a small card of controls. tint 0.75 keeps the text at 4.5:1 or more over any picture. */}
        <GlassCard tint={solid ? 1 : 0.75} className="absolute bottom-4 left-4 flex items-center gap-3 p-4">
          <span className="font-semibold">Trip to the coast</span>
          {/* No glass inside glass: the button gets a plain fill. */}
          <button type="button" onClick={save} className="min-h-11 rounded-full border border-transparent bg-neutral-900 px-4 text-white">
            Save
          </button>
          <GlassBadge tint={solid ? 1 : 0.82} className="absolute -top-2 -right-2 bg-blue-700 text-white">
            New
          </GlassBadge>
        </GlassCard>
      </div>

      {/* Solid panel. shimmer={false}: the shimmer dims the label below 4.5:1. */}
      <div className="bg-white p-4 dark:bg-neutral-900">
        <GlassSlideToConfirm
          shimmer={false}
          pendingLabel="Sending"
          successLabel="Sent"
          errorLabel="Not sent, slide again"
          onConfirm={send}
        >
          Slide to send
        </GlassSlideToConfirm>
      </div>
    </section>
  )
}
