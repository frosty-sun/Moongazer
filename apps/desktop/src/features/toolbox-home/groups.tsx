// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import type { ReactNode } from "react"
import { Switch } from "@/components/Switch"
import { Tip } from "@/components/Tip"
import { cn } from "@/lib/cn"

type GroupProps = {
  title: string
  children: ReactNode
  /** The grid of the group's cells, such as `sm:grid-cols-2 lg:grid-cols-3`; one column by default. */
  className?: string
}

/**
 * Settings that belong together in one inset box: a small title, and under
 * it a grid of cells. The cells are a label over its control, so several fit
 * on a line without a long label pushing its control aside.
 */
export function Group({ title, children, className }: GroupProps) {
  return (
    <section className="glass-inset flex flex-col gap-2 rounded-[12px] bg-surface-secondary p-3">
      <h3 className="text-[12px] font-medium text-muted">{title}</h3>
      <div className={cn("grid gap-x-4 gap-y-3", className)}>{children}</div>
    </section>
  )
}

type CellProps = {
  title: string
  /** On the title, as a tip: the grid has no room for a line under each label. */
  hint?: string
  children: ReactNode
  className?: string
}

/** A label over its control; `hint` is a tip on the label. */
export function Cell({ title, hint, children, className }: CellProps) {
  return (
    <div className={cn("flex min-w-0 flex-col gap-1.5", className)}>
      {hint ? (
        <Tip content={hint}>
          <span className="w-fit text-[12px] text-muted">{title}</span>
        </Tip>
      ) : (
        <span className="text-[12px] text-muted">{title}</span>
      )}
      <div className="flex min-w-0 flex-wrap items-center gap-2">{children}</div>
    </div>
  )
}

type ToggleCellProps = {
  title: string
  checked: boolean
  onChange: (on: boolean) => void
  /** Under the title; none in a dense grid. */
  hint?: string
  /** Given, the switch is off-limits and this says why. */
  disabledHint?: string
}

/** A title and its switch on one line, as a grid cell. */
export function ToggleCell({ title, checked, onChange, hint, disabledHint }: ToggleCellProps) {
  return (
    <div
      className={cn(
        "flex min-w-0 items-center justify-between gap-3",
        hint ? "min-h-10" : "min-h-9",
      )}
    >
      <span className="flex min-w-0 flex-col gap-0.5">
        <span className="text-[13px] leading-5">{title}</span>
        {(disabledHint ?? hint) && (
          <span className="text-[12px] leading-4 text-muted">{disabledHint ?? hint}</span>
        )}
      </span>
      <Switch
        checked={checked}
        label={title}
        disabled={disabledHint !== undefined}
        onChange={onChange}
      />
    </div>
  )
}

type ToggleGridProps = {
  items: readonly { title: string; checked: boolean; onChange: (on: boolean) => void }[]
  /** Two columns on a narrow window, three from `lg`; the labels wrap rather than overflow. */
  className?: string
}

/** Many switches in a compact grid, two or three to a line. */
export function ToggleGrid({ items, className }: ToggleGridProps) {
  return (
    <div className={cn("grid grid-cols-2 gap-x-4 gap-y-1 lg:grid-cols-3", className)}>
      {items.map(item => (
        <ToggleCell key={item.title} {...item} />
      ))}
    </div>
  )
}
