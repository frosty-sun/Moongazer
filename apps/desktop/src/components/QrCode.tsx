// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { useEffect, useRef } from "react"
import { encodeQr } from "@/lib/qr"

type Props = { value: string /** Its width and height in px. */; size: number; label: string }

/** A QR code drawn on a canvas, each module on whole pixels; white behind, so a phone reads it. */
export function QrCode({ value, size, label }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const element = canvas.current
    if (!element) return
    const code = encodeQr(value)
    const ratio = window.devicePixelRatio || 1
    const scale = Math.max(1, Math.ceil((size * ratio) / code.size))
    const pixels = code.size * scale
    element.width = pixels
    element.height = pixels
    const context = element.getContext("2d")
    if (!context) return
    context.fillStyle = "#fff"
    context.fillRect(0, 0, pixels, pixels)
    context.fillStyle = "#000"
    for (const [r, row] of code.dark.entries())
      for (const [c, on] of row.entries())
        if (on) context.fillRect(c * scale, r * scale, scale, scale)
  }, [value, size])
  return (
    <canvas
      ref={canvas}
      role="img"
      aria-label={label}
      style={{ width: size, height: size }}
      className="rounded-[8px]"
    />
  )
}
