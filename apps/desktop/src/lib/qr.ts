// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

/**
 * A QR code of a short piece of text (byte mode, error correction M,
 * versions 1 to 10), as the modules to draw. Written here so a sign-in code
 * is rendered on a canvas at home; nothing is asked of a third party.
 */

/** Per version: the error correction codewords of a block, then the data codewords of each block. */
export const QR_BLOCKS: readonly (readonly [ec: number, data: readonly number[]])[] = [
  [10, [16]],
  [16, [28]],
  [26, [44]],
  [18, [32, 32]],
  [24, [43, 43]],
  [16, [27, 27, 27, 27]],
  [18, [31, 31, 31, 31]],
  [22, [38, 38, 39, 39]],
  [22, [36, 36, 36, 37, 37]],
  [26, [43, 43, 43, 44, 44]],
]

/** Where the alignment patterns' centers lie, per version; none in version 1. */
const ALIGNMENT: readonly (readonly number[])[] = [
  [],
  [6, 18],
  [6, 22],
  [6, 26],
  [6, 30],
  [6, 34],
  [6, 22, 38],
  [6, 24, 42],
  [6, 26, 46],
  [6, 28, 50],
]

export const EXP = new Uint8Array(512)
const LOG = new Uint8Array(256)
{
  let x = 1
  for (let i = 0; i < 255; i++) {
    EXP[i] = x
    LOG[x] = i
    x <<= 1
    if (x & 0x100) x ^= 0x11d
  }
  for (let i = 255; i < 512; i++) EXP[i] = EXP[i - 255] ?? 0
}

const mul = (a: number, b: number) =>
  a === 0 || b === 0 ? 0 : (EXP[(LOG[a] ?? 0) + (LOG[b] ?? 0)] ?? 0)

/** The generator polynomial of `n` error correction codewords, highest degree first. */
function generator(n: number) {
  let poly: number[] = [1]
  for (let i = 0; i < n; i++) {
    const next = new Array<number>(poly.length + 1).fill(0)
    for (let k = 0; k < poly.length; k++) {
      const coefficient = poly[k] ?? 0
      next[k] = (next[k] ?? 0) ^ coefficient
      next[k + 1] = (next[k + 1] ?? 0) ^ mul(coefficient, EXP[i] ?? 0)
    }
    poly = next
  }
  return poly
}

/** The error correction codewords of one block. */
function corrections(data: readonly number[], ec: number) {
  const gen = generator(ec)
  const work = [...data, ...new Array<number>(ec).fill(0)]
  for (let i = 0; i < data.length; i++) {
    const factor = work[i] ?? 0
    for (let k = 1; k < gen.length; k++) work[i + k] = (work[i + k] ?? 0) ^ mul(gen[k] ?? 0, factor)
  }
  return work.slice(data.length)
}

export type QrCode = {
  /** Modules a side: 17 + 4 × version. */
  size: number
  version: number
  /** `dark[row][col]`: 1 for a dark module. */
  dark: number[][]
}

export class QrTooLongError extends Error {
  constructor(length: number) {
    super(`a QR code holds at most ${length} bytes`)
    this.name = "QrTooLongError"
  }
}

/** The version chosen for `text` and its codewords in reading order, before placement. */
export function encodedStream(text: string): { version: number; stream: number[] } {
  const bytes = new TextEncoder().encode(text)
  const capacity = QR_BLOCKS.map(([, data], index) => {
    const codewords = data.reduce((a, b) => a + b, 0)
    return Math.floor((codewords * 8 - 4 - (index < 9 ? 8 : 16)) / 8)
  })
  const version = capacity.findIndex(holds => holds >= bytes.length)
  const longest = capacity[capacity.length - 1] ?? 0
  if (version < 0) throw new QrTooLongError(longest)
  const [ec = 0, dataBlocks = []] = QR_BLOCKS[version] ?? []
  const total = dataBlocks.reduce((a, b) => a + b, 0) + ec * dataBlocks.length
  // The bits: mode, length, the text, up to four zero bits, then pad bytes.
  const bits: number[] = []
  const push = (value: number, width: number) => {
    for (let i = width - 1; i >= 0; i--) bits.push((value >> i) & 1)
  }
  push(0b0100, 4)
  push(bytes.length, version < 9 ? 8 : 16)
  for (const byte of bytes) push(byte, 8)
  push(0, Math.min(4, total * 8 - bits.length))
  const codewords: number[] = []
  for (let i = 0; i < bits.length; i += 8) {
    let value = 0
    for (let k = 0; k < 8; k++) value = (value << 1) | (bits[i + k] ?? 0)
    codewords.push(value)
  }
  for (let pad = 0xec; codewords.length < total; pad ^= 0xec ^ 0x11) codewords.push(pad)
  // The blocks, their data interleaved, then their error correction interleaved.
  const blocks: number[][] = []
  for (let at = 0, index = 0; index < dataBlocks.length; at += dataBlocks[index++] ?? 0)
    blocks.push(codewords.slice(at, at + (dataBlocks[index] ?? 0)))
  const parity = blocks.map(block => corrections(block, ec))
  const stream: number[] = []
  const longestBlock = Math.max(...dataBlocks)
  for (let i = 0; i < longestBlock; i++)
    for (const block of blocks) {
      const value = block[i]
      if (value !== undefined) stream.push(value)
    }
  for (let i = 0; i < ec; i++) for (const block of parity) stream.push(block[i] ?? 0)
  return { version: version + 1, stream }
}

/** The bytes of a QR code for `text`: its version is the smallest that holds it. */
export function encodeQr(text: string): QrCode {
  const { version, stream } = encodedStream(text)
  return draw(version, stream)
}

type Mask = (row: number, col: number) => boolean

const MASKS: readonly Mask[] = [
  (r, c) => (r + c) % 2 === 0,
  r => r % 2 === 0,
  (_r, c) => c % 3 === 0,
  (r, c) => (r + c) % 3 === 0,
  (r, c) => (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0,
  (r, c) => ((r * c) % 2) + ((r * c) % 3) === 0,
  (r, c) => (((r * c) % 2) + ((r * c) % 3)) % 2 === 0,
  (r, c) => (((r + c) % 2) + ((r * c) % 3)) % 2 === 0,
]

/** A grid of modules: 1 dark, 0 light; out of range reads as 0. */
class Grid {
  readonly cells: Uint8Array
  readonly size: number
  constructor(size: number) {
    this.size = size
    this.cells = new Uint8Array(size * size)
  }
  get(row: number, col: number) {
    return row >= 0 && row < this.size && col >= 0 && col < this.size
      ? (this.cells[row * this.size + col] ?? 0)
      : 0
  }
  set(row: number, col: number, on: number | boolean) {
    if (row >= 0 && row < this.size && col >= 0 && col < this.size)
      this.cells[row * this.size + col] = on ? 1 : 0
  }
  rows() {
    return Array.from({ length: this.size }, (_, r) =>
      Array.from(this.cells.slice(r * this.size, (r + 1) * this.size)),
    )
  }
}

/** The 15 format bits of error correction M under `mask`, as written. */
function format(mask: number) {
  let rem = mask << 3
  for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >> 9) * 0x537)
  return (((mask << 3) << 10) | rem) ^ 0x5412
}

/** The 18 bits that tell the version, for versions from 7 on. */
function versionInfo(version: number) {
  let rem = version
  for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >> 11) * 0x1f25)
  return (version << 12) | rem
}

function draw(version: number, stream: readonly number[]): QrCode {
  const size = 17 + 4 * version
  const fixed = fixedModules(version)
  let best: QrCode | null = null
  let bestScore = Number.POSITIVE_INFINITY
  for (let mask = 0; mask < MASKS.length; mask++) {
    const dark = pattern(version)
    let at = 0
    const next = () =>
      at < stream.length * 8 ? ((stream[Math.floor(at / 8)] ?? 0) >> (7 - (at++ & 7))) & 1 : 0
    const rule = MASKS[mask] ?? (() => false)
    // Two columns at a time from the right, up then down, past the timing column.
    for (let col = size - 1; col > 0; col -= 2) {
      if (col === 6) col--
      for (let step = 0; step < size; step++) {
        const row = ((col + 1) & 2) === 0 ? size - 1 - step : step
        for (const c of [col, col - 1]) {
          if (fixed.get(row, c) || c < 0) continue
          dark.set(row, c, (next() === 1) !== rule(row, c))
        }
      }
    }
    writeFormat(dark, format(mask))
    const score = penalty(dark)
    if (score < bestScore) {
      bestScore = score
      best = { size, version, dark: dark.rows() }
    }
  }
  // The first mask always scores; a code without one would be a bug, not a state to show.
  if (!best) throw new Error("no QR mask scored")
  return best
}

/** A grid of the function patterns, the data modules left light. */
function pattern(version: number) {
  const size = 17 + 4 * version
  const dark = new Grid(size)
  const last = size - 1
  for (const [r0, c0] of [
    [0, 0],
    [0, size - 7],
    [size - 7, 0],
  ]) {
    for (let r = 0; r < 7; r++)
      for (let c = 0; c < 7; c++) {
        const ring = Math.max(Math.abs(r - 3), Math.abs(c - 3))
        dark.set((r0 ?? 0) + r, (c0 ?? 0) + c, ring !== 2)
      }
  }
  for (let i = 8; i < size - 8; i++) {
    dark.set(6, i, i % 2 === 0)
    dark.set(i, 6, i % 2 === 0)
  }
  for (const r of ALIGNMENT[version - 1] ?? [])
    for (const c of ALIGNMENT[version - 1] ?? []) {
      // The corners hold the finders; their alignment pattern is not there.
      if ((r === 6 && c === 6) || (r === 6 && c === last - 6) || (r === last - 6 && c === 6))
        continue
      for (let dr = -2; dr <= 2; dr++)
        for (let dc = -2; dc <= 2; dc++)
          dark.set(r + dr, c + dc, Math.max(Math.abs(dr), Math.abs(dc)) % 2 === 0)
    }
  dark.set(size - 8, 8, true)
  return dark
}

/** Which modules the function patterns and the format information take. */
function fixedModules(version: number) {
  const size = 17 + 4 * version
  const fixed = new Grid(size)
  const mark = (r0: number, c0: number) => {
    for (let r = -1; r <= 7; r++) for (let c = -1; c <= 7; c++) fixed.set(r0 + r, c0 + c, true)
  }
  mark(0, 0)
  mark(0, size - 7)
  mark(size - 7, 0)
  for (let i = 8; i < size - 8; i++) {
    fixed.set(6, i, true)
    fixed.set(i, 6, true)
  }
  for (const r of ALIGNMENT[version - 1] ?? [])
    for (const c of ALIGNMENT[version - 1] ?? []) {
      if ((r === 6 && c === 6) || (r === 6 && c === size - 7) || (r === size - 7 && c === 6))
        continue
      for (let dr = -2; dr <= 2; dr++)
        for (let dc = -2; dc <= 2; dc++) fixed.set(r + dr, c + dc, true)
    }
  // The format information: around the top-left finder, and beside the other two.
  for (let i = 0; i <= 8; i++) {
    if (i !== 6) {
      fixed.set(8, i, true)
      fixed.set(i, 8, true)
    }
  }
  for (let i = 0; i < 8; i++) {
    fixed.set(8, size - 1 - i, true)
    fixed.set(size - 1 - i, 8, true)
  }
  fixed.set(size - 8, 8, true)
  if (version >= 7)
    for (let i = 0; i < 6; i++)
      for (let c = 0; c < 3; c++) {
        fixed.set(i, size - 11 + c, true)
        fixed.set(size - 11 + c, i, true)
      }
  return fixed
}

function writeFormat(dark: Grid, bits: number) {
  const size = dark.size
  const bit = (i: number) => ((bits >> i) & 1) === 1
  for (let i = 0; i <= 5; i++) dark.set(8, i, bit(14 - i))
  dark.set(8, 7, bit(8))
  dark.set(8, 8, bit(7))
  dark.set(7, 8, bit(6))
  for (let i = 0; i <= 4; i++) dark.set(5 - i, 8, bit(5 - i))
  for (let i = 0; i <= 7; i++) dark.set(8, size - 1 - i, bit(14 - i))
  for (let i = 0; i <= 6; i++) dark.set(size - 1 - i, 8, bit(7 - i))
  dark.set(size - 8, 8, true)
  // The version, from 7 on, in two 3 × 6 blocks; the lowest bit at each block's corner.
  if (size >= 45) {
    const info = versionInfo((size - 17) / 4)
    const versionBit = (i: number) => ((info >> i) & 1) === 1
    for (let i = 0; i < 18; i++) {
      dark.set(Math.floor(i / 3), size - 11 + (i % 3), versionBit(i))
      dark.set(size - 11 + (i % 3), Math.floor(i / 3), versionBit(i))
    }
  }
}

/** How badly a mask breaks the reading rules; the lowest is picked. */
function penalty(dark: Grid): number {
  const size = dark.size
  let score = 0
  const lines = Array.from({ length: size * 2 }, (_, index) =>
    Array.from({ length: size }, (_, i) =>
      index < size ? dark.get(index, i) : dark.get(i, index - size),
    ),
  )
  for (const line of lines) {
    let run = 1
    for (let i = 1; i <= size; i++) {
      if (i < size && line[i] === line[i - 1]) run++
      else {
        if (run >= 5) score += 3 + run - 5
        run = 1
      }
    }
    for (let i = 0; i + 11 <= size; i++) {
      const window = line.slice(i, i + 11).join("")
      if (window === "00001011101" || window === "10111010000") score += 40
    }
  }
  for (let r = 0; r + 1 < size; r++)
    for (let c = 0; c + 1 < size; c++) {
      const on = dark.get(r, c)
      if (on === dark.get(r, c + 1) && on === dark.get(r + 1, c) && on === dark.get(r + 1, c + 1))
        score += 3
    }
  const darkCount = dark.cells.reduce((sum, on) => sum + on, 0)
  return score + Math.floor(Math.abs((darkCount * 100) / (size * size) - 50) / 5) * 10
}
