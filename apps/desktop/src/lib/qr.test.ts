// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import { EXP, encodedStream, encodeQr, QR_BLOCKS, QrTooLongError } from "./qr"

const FINDER = "#######/#.....#/#.###.#/#.###.#/#.###.#/#.....#/#######"
/** How many bytes each version holds in byte mode at level M. */
const CAPACITY = [14, 26, 42, 62, 84, 106, 122, 151, 179, 213]

function square(code: ReturnType<typeof encodeQr>, row: number, col: number) {
  const rows: string[] = []
  for (let r = 0; r < 7; r++)
    rows.push(
      code.dark[row + r]
        ?.slice(col, col + 7)
        .map(on => (on ? "#" : "."))
        .join("") ?? "",
    )
  return rows.join("/")
}

/** A polynomial over GF(256) at `x`, highest degree first. */
function evaluate(codeword: number[], x: number) {
  let y = 0
  for (const coefficient of codeword) y = gf(y, x) ^ coefficient
  return y
}

function gf(a: number, b: number) {
  if (a === 0 || b === 0) return 0
  const logA = Array.from(EXP.slice(0, 255)).indexOf(a)
  const logB = Array.from(EXP.slice(0, 255)).indexOf(b)
  return EXP[logA + logB] ?? 0
}

it("draws the function patterns of every version", () => {
  for (let version = 1; version <= 10; version++) {
    const code = encodeQr("x".repeat(CAPACITY[version - 1] ?? 1))
    expect(code.version).toBe(version)
    expect(code.size).toBe(17 + 4 * version)
    const last = code.size - 1
    expect(square(code, 0, 0)).toBe(FINDER)
    expect(square(code, 0, last - 6)).toBe(FINDER)
    expect(square(code, last - 6, 0)).toBe(FINDER)
    // The separators stay light and the timing lines alternate.
    for (let i = 0; i <= 7; i++) {
      expect(code.dark[7]?.[i]).toBe(0)
      expect(code.dark[i]?.[7]).toBe(0)
    }
    for (let i = 8; i < last - 8; i++) {
      expect(code.dark[6]?.[i]).toBe(i % 2 === 0 ? 1 : 0)
      expect(code.dark[i]?.[6]).toBe(i % 2 === 0 ? 1 : 0)
    }
    // The dark module, and a format that says level M on every mask tried.
    expect(code.dark[last - 7]?.[8]).toBe(1)
  }
})

it("writes byte mode with its length, pads, and corrects every block", () => {
  // Version 1 at level M: 16 data codewords, 10 of correction, one block.
  const first = encodedStream("HELLO WORLD")
  expect(first.version).toBe(1)
  // 0100 (bytes), 00001011 (eleven), the text, four zero bits, then the pad bytes.
  expect(first.stream.slice(0, 16)).toEqual([
    0x40, 0xb4, 0x84, 0x54, 0xc4, 0xc4, 0xf2, 0x05, 0x74, 0xf5, 0x24, 0xc4, 0x40, 0xec, 0x11, 0xec,
  ])
  expect(first.stream).toHaveLength(26)
  // Every version: each block, data and correction taken back out of the
  // interleaved stream, is a codeword: it vanishes at the generator's roots.
  for (let v = 1; v <= 10; v++) {
    const { version, stream } = encodedStream("a".repeat(CAPACITY[v - 1] ?? 1))
    expect(version).toBe(v)
    const [ec = 0, data = []] = QR_BLOCKS[v - 1] ?? []
    const count = data.length
    const longest = Math.max(...data)
    const positions: number[][] = data.map(() => [])
    let at = 0
    for (let i = 0; i < longest; i++)
      for (let b = 0; b < count; b++)
        if (i < (data[b] ?? 0)) {
          positions[b]?.push(at)
          at++
        }
    const dataLength = at
    for (let b = 0; b < count; b++) {
      const block = (positions[b] ?? []).map(index => stream[index] ?? 0)
      const parity = Array.from({ length: ec }, (_, k) => stream[dataLength + k * count + b] ?? 0)
      for (let root = 0; root < ec; root++)
        expect(evaluate([...block, ...parity], EXP[root] ?? 0)).toBe(0)
    }
    expect(stream).toHaveLength(dataLength + ec * count)
  }
})

it("picks the smallest version that holds the text, and refuses a longer one", () => {
  expect(encodeQr("a").version).toBe(1)
  expect(encodeQr("a".repeat(14)).version).toBe(1)
  expect(encodeQr("a".repeat(15)).version).toBe(2)
  expect(encodeQr("a".repeat(84)).version).toBe(5)
  expect(encodeQr("a".repeat(85)).version).toBe(6)
  expect(encodeQr("a".repeat(160)).version).toBe(9)
  expect(encodeQr("a".repeat(213)).version).toBe(10)
  expect(() => encodeQr("a".repeat(300))).toThrow(QrTooLongError)
})

it("never leaves a line one color end to end", () => {
  const code = encodeQr("https://user.bh3.com/qr_login/qr?ticket=abcdefghijklmnop")
  const all = "#".repeat(code.size)
  const none = ".".repeat(code.size)
  const lines = [
    ...code.dark.map(row => row.join("")),
    ...(code.dark[0]?.map((_, c) => code.dark.map(row => row[c]).join("")) ?? []),
  ]
  for (const line of lines) expect(line === all || line === none).toBe(false)
})

it("codes text outside ASCII as UTF-8 bytes", () => {
  // Thirteen characters, fifteen bytes: too many for version 1, which holds fourteen.
  const code = encodeQr("caf\u00e9 \u00fcn\u00efcode")
  expect(code.version).toBe(2)
  expect(code.dark).toHaveLength(25)
})
