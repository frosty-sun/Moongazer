// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import qrcode from "qrcode-generator"

/**
 * A QR code as rows of modules for the canvas. The encoding is done by
 * Kazuhiko Arase's QR Code Generator (MIT), whose output is read by the
 * miHoYo BBS app; the host only draws the modules with a quiet zone.
 */
export type QrCode = {
  /** Modules a side: 17 + 4 × version. */
  size: number
  version: number
  /** `dark[row][col]`: 1 for a dark module. */
  dark: number[][]
}

export class QrTooLongError extends Error {
  constructor() {
    super("the login link is too long for a QR code")
    this.name = "QrTooLongError"
  }
}

/** Encodes `text` as a byte-mode QR code with error correction M. */
export function encodeQr(text: string): QrCode {
  const code = qrcode(0, "M")
  code.addData(text, "Byte")
  try {
    code.make()
  } catch (error) {
    // The upstream encoder throws its overflow error as a bare string.
    if (String(error).includes("overflow")) throw new QrTooLongError()
    throw error
  }
  const size = code.getModuleCount()
  const dark = Array.from({ length: size }, (_, row) =>
    Array.from({ length: size }, (_, column) => (code.isDark(row, column) ? 1 : 0)),
  )
  return { size, version: (size - 17) / 4, dark }
}
