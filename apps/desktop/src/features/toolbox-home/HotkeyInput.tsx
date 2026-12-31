// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { X } from "lucide-react"
import { useState } from "react"

type HotkeyInputProps = {
  /** Windows virtual-key code, or 0 when the shortcut is not set. */
  value: number
  label: string
  unsetLabel: string
  recordingLabel: string
  clearLabel: string
  onChange: (virtualKey: number) => void
}

const NAMED_KEYS: Readonly<Record<string, number>> = {
  Backspace: 0x08,
  Tab: 0x09,
  Enter: 0x0d,
  NumpadEnter: 0x0d,
  Pause: 0x13,
  CapsLock: 0x14,
  Escape: 0x1b,
  Space: 0x20,
  PageUp: 0x21,
  PageDown: 0x22,
  End: 0x23,
  Home: 0x24,
  ArrowLeft: 0x25,
  ArrowUp: 0x26,
  ArrowRight: 0x27,
  ArrowDown: 0x28,
  PrintScreen: 0x2c,
  Insert: 0x2d,
  Delete: 0x2e,
  NumLock: 0x90,
  ScrollLock: 0x91,
  NumpadMultiply: 0x6a,
  NumpadAdd: 0x6b,
  NumpadSubtract: 0x6d,
  NumpadDecimal: 0x6e,
  NumpadDivide: 0x6f,
  Backquote: 0xc0,
  Minus: 0xbd,
  Equal: 0xbb,
  BracketLeft: 0xdb,
  BracketRight: 0xdd,
  Backslash: 0xdc,
  Semicolon: 0xba,
  Quote: 0xde,
  Comma: 0xbc,
  Period: 0xbe,
  Slash: 0xbf,
  IntlBackslash: 0xe2,
  IntlRo: 0xe1,
  IntlYen: 0xdc,
}

const MODIFIERS = new Set([
  "Alt",
  "AltGraph",
  "Control",
  "Fn",
  "Meta",
  "OS",
  "Shift",
  "Symbol",
  "SymbolLock",
])

function isModifierKey(key: string): boolean {
  return MODIFIERS.has(key)
}

/**
 * The Windows virtual-key code for the pressed key, matching the values the
 * game plugin compares with `WM_KEYDOWN`. `code` is the physical key, so
 * Shift+1 is still VK_1 and the numpad keeps its own key codes.
 */
export function virtualKeyFromEvent(event: Pick<KeyboardEvent, "key" | "code">): number | null {
  if (isModifierKey(event.key)) return null
  const { code, key } = event
  const named = NAMED_KEYS[code]
  if (named !== undefined) return named
  const letter = /^Key([A-Z])$/.exec(code)
  if (letter?.[1]) return 0x41 + letter[1].charCodeAt(0) - 65
  const digit = /^Digit([0-9])$/.exec(code)
  if (digit?.[1]) return 0x30 + Number(digit[1])
  const functionKey = /^F([0-9]{1,2})$/.exec(code)
  if (functionKey?.[1]) {
    const number = Number(functionKey[1])
    if (number >= 1 && number <= 24) return 0x70 + number - 1
  }
  const numpad = /^Numpad([0-9])$/.exec(code)
  if (numpad?.[1]) return 0x60 + Number(numpad[1])
  // A synthesized event or a layout without a physical code still has `key`.
  if (/^[a-zA-Z]$/.test(key)) return 0x41 + key.toUpperCase().charCodeAt(0) - 65
  if (/^[0-9]$/.test(key)) return 0x30 + Number(key)
  const namedKey = NAMED_KEYS[key]
  return namedKey ?? null
}

const DISPLAY_NAMES: Readonly<Record<number, string>> = {
  8: "Backspace",
  9: "Tab",
  13: "Enter",
  16: "Shift",
  17: "Ctrl",
  18: "Alt",
  19: "Pause",
  20: "Caps Lock",
  27: "Esc",
  32: "Space",
  33: "Page Up",
  34: "Page Down",
  35: "End",
  36: "Home",
  37: "Left",
  38: "Up",
  39: "Right",
  40: "Down",
  44: "Print Screen",
  45: "Insert",
  46: "Delete",
  106: "Num *",
  107: "Num +",
  109: "Num -",
  110: "Num .",
  111: "Num /",
  144: "Num Lock",
  145: "Scroll Lock",
  186: ";",
  187: "=",
  188: ",",
  189: "-",
  190: ".",
  191: "/",
  192: "`",
  219: "[",
  220: "\\",
  221: "]",
  222: "'",
}

/** A readable name for a stored virtual-key code; "not set" is localized by the caller. */
export function virtualKeyName(value: number, unsetLabel: string): string {
  if (value === 0) return unsetLabel
  if (value >= 0x30 && value <= 0x39) return String.fromCharCode(value)
  if (value >= 0x41 && value <= 0x5a) return String.fromCharCode(value)
  if (value >= 0x60 && value <= 0x69) return `Num ${value - 0x60}`
  if (value >= 0x70 && value <= 0x87) return `F${value - 0x70 + 1}`
  return DISPLAY_NAMES[value] ?? `VK 0x${value.toString(16).toUpperCase().padStart(2, "0")}`
}

/**
 * Click to record the next single key. Esc or leaving the control cancels.
 * CitlaliIsland reads one `WM_KEYDOWN` key code and has no modifier mask, so
 * this deliberately saves a single key rather than a key combination.
 */
export function HotkeyInput({
  value,
  label,
  unsetLabel,
  recordingLabel,
  clearLabel,
  onChange,
}: HotkeyInputProps) {
  const [recording, setRecording] = useState(false)
  return (
    <>
      <button
        type="button"
        aria-label={label}
        aria-pressed={recording}
        className={`mg-field flex h-8 min-w-[118px] cursor-pointer items-center justify-center rounded-[8px] border px-3 text-[12px] font-medium ${
          recording ? "border-(--accent) text-(--accent-text)" : value === 0 ? "text-muted" : ""
        }`}
        onBlur={() => setRecording(false)}
        onClick={() => setRecording(true)}
        onKeyDown={event => {
          if (!recording) return
          event.preventDefault()
          event.stopPropagation()
          if (event.key === "Escape") {
            setRecording(false)
            return
          }
          // The plugin has no modifier condition; wait for a single key instead.
          if (event.ctrlKey || event.altKey || event.metaKey) return
          const virtualKey = virtualKeyFromEvent(event.nativeEvent)
          if (virtualKey === null) return
          setRecording(false)
          if (virtualKey !== value) onChange(virtualKey)
        }}
      >
        {recording ? recordingLabel : virtualKeyName(value, unsetLabel)}
      </button>
      {value !== 0 && !recording && (
        <button
          type="button"
          aria-label={clearLabel}
          title={clearLabel}
          className="flex size-8 cursor-pointer items-center justify-center rounded-[8px] border border-border text-muted hover:text-foreground"
          onClick={() => onChange(0)}
        >
          <X aria-hidden className="size-3.5" />
        </button>
      )}
    </>
  )
}
