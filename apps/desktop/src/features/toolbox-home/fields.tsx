// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { type ReactNode, useState } from "react"
import { Switch } from "@/components/Switch"
import { cn } from "@/lib/cn"

/**
 * The launch settings' rows. A list's rows are divided by lines, a title on
 * the left and its control on the right, as the settings page's.
 */
export function SettingList({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div
      className={`flex flex-col [&>*+*]:border-t [&>*+*]:border-(--separator) ${className ?? ""}`}
    >
      {children}
    </div>
  )
}

type SettingProps = {
  title: string
  hint?: ReactNode
  error?: string | null
  className?: string
  children?: ReactNode
}

export function Setting({ title, hint, error, className, children }: SettingProps) {
  return (
    <div
      className={`flex min-h-12 flex-wrap items-center justify-between gap-x-6 gap-y-2 py-3 ${className ?? ""}`}
    >
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="text-sm">{title}</span>
        {hint && <span className="text-[12px] text-muted">{hint}</span>}
        {error && <span className="select-text text-[12px] text-(--err)">{error}</span>}
      </div>
      {children && <div className="flex flex-wrap items-center justify-end gap-2">{children}</div>}
    </div>
  )
}

type ToggleProps = {
  title: string
  checked: boolean
  onChange: (on: boolean) => void
  className?: string
  /** Given, the switch is off-limits and this says why. */
  disabledHint?: string
  hint?: ReactNode
}

/** A row with a switch; the control to its right. */
export function Toggle({ title, checked, onChange, className, disabledHint, hint }: ToggleProps) {
  return (
    <Setting title={title} hint={disabledHint ?? hint} className={className}>
      <Switch
        checked={checked}
        label={title}
        disabled={disabledHint !== undefined}
        onChange={onChange}
      />
    </Setting>
  )
}

const FIELD =
  "mg-field flex h-7 min-w-0 items-center gap-1.5 rounded-[8px] border bg-(--field-background) px-2"
const INPUT = "min-w-0 flex-1 bg-transparent text-[13px] text-foreground outline-none"

type NumberProps = {
  value: number
  label: string
  min?: number
  max?: number
  /** After the number, such as the unit. */
  unit?: string
  disabled?: boolean
  /** Its width; 7rem by default. */
  className?: string
  /** Once the number is typed whole: on blur, Enter or the arrows. */
  onCommit: (value: number) => void
}

/** A number typed in a field; saved whole, not on each keystroke. */
export function NumberInput({
  value,
  label,
  min,
  max,
  unit,
  disabled,
  className,
  onCommit,
}: NumberProps) {
  const [typed, setTyped] = useState(String(value))
  const [shown, setShown] = useState(value)
  if (shown !== value) {
    setShown(value)
    setTyped(String(value))
  }
  const commit = () => {
    const n = Number(typed)
    const next = Number.isFinite(n) ? Math.min(max ?? n, Math.max(min ?? n, Math.round(n))) : value
    setTyped(String(next))
    if (next !== value) onCommit(next)
  }
  return (
    <label className={cn(FIELD, "w-28", className)}>
      <span className="sr-only">{label}</span>
      <input
        type="number"
        inputMode="numeric"
        value={typed}
        min={min}
        max={max}
        disabled={disabled}
        aria-label={label}
        onChange={e => setTyped(e.currentTarget.value)}
        onBlur={commit}
        onKeyDown={e => {
          if (e.key === "Enter") commit()
        }}
        className={`${INPUT} tabular text-right`}
      />
      {unit && <span className="flex-none text-[12px] text-muted">{unit}</span>}
    </label>
  )
}

type TextProps = {
  value: string
  label: string
  placeholder?: string
  /** Its width; 18rem at most, as wide as its cell at least. */
  className?: string
  onCommit: (text: string) => void
}

type PathProps = TextProps

/** A program's path, saved whole once left. */
export function PathInput(props: PathProps) {
  return <Text {...props} mono />
}

/** A name or a list, saved whole once left. */
export function TextInput(props: TextProps) {
  return <Text {...props} />
}

function Text({
  value,
  label,
  placeholder,
  className,
  onCommit,
  mono,
}: TextProps & { mono?: boolean }) {
  const [typed, setTyped] = useState(value)
  const [shown, setShown] = useState(value)
  if (shown !== value) {
    setShown(value)
    setTyped(value)
  }
  return (
    <label className={cn(FIELD, "w-72 max-w-full", className)}>
      <span className="sr-only">{label}</span>
      <input
        value={typed}
        placeholder={placeholder}
        aria-label={label}
        spellCheck={false}
        onChange={e => setTyped(e.currentTarget.value)}
        onBlur={() => {
          setTyped(value)
          if (typed.trim() !== value) onCommit(typed.trim())
        }}
        className={`${INPUT} ${mono ? "font-mono text-[12px]" : ""}`}
      />
    </label>
  )
}
