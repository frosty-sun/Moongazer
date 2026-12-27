// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import { encodeQr, QrTooLongError } from "./qr"

const URL =
  "https://user.mihoyo.com/login-platform/mobile.html?expire=1798339720&tk=8ed17980-1011-49dc-93c0-93f3cb173951&token_types=1#/login/qr"

it("encodes the login link as a complete, square module grid", () => {
  const code = encodeQr(URL)
  expect(code.size).toBe(17 + 4 * code.version)
  expect(code.dark).toHaveLength(code.size)
  for (const row of code.dark) {
    expect(row).toHaveLength(code.size)
    expect(row.every(module => module === 0 || module === 1)).toBe(true)
  }
})

it("draws the three finder patterns with their light separators", () => {
  const { size, dark } = encodeQr(URL)
  for (const [rowStart, columnStart] of [
    [0, 0],
    [0, size - 7],
    [size - 7, 0],
  ] as const) {
    for (let row = 0; row < 7; row++)
      for (let column = 0; column < 7; column++) {
        const ring = Math.max(Math.abs(row - 3), Math.abs(column - 3))
        expect(dark[rowStart + row]?.[columnStart + column]).toBe(ring === 2 ? 0 : 1)
      }
  }
})

it("puts a dark module at the fixed position and keeps a short input small", () => {
  const short = encodeQr("a")
  expect(short.version).toBe(1)
  expect(short.size).toBe(21)
  expect(short.dark[short.size - 8]?.[8]).toBe(1)
})

it("reports a link too long for any byte-mode code", () => {
  expect(() => encodeQr("a".repeat(5000))).toThrow(QrTooLongError)
})
