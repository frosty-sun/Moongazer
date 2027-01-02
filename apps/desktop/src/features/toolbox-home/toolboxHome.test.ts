// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import { text } from "@/i18n"
import { DEFAULT_LAUNCH_SETTINGS } from "@/lib/backend/toolbox"
import { phaseLabel, todaysReward } from "./AccountCard"
import { blacklistItems } from "./EnhanceTabs"
import { errorText } from "./errors"
import { virtualKeyFromEvent, virtualKeyName } from "./HotkeyInput"
import { enhancements } from "./LaunchHero"

const t = text.toolbox

it("says what a start needs in the player's words, keeping what only the backend knows", () => {
  expect(errorText({ kind: "notElevated", message: "not elevated" })).toBe(t.errors.notElevated)
  expect(errorText({ kind: "content", message: "CitlaliIsland_0.1.3.dll" })).toBe(
    t.missing("CitlaliIsland_0.1.3.dll"),
  )
  expect(errorText({ kind: "islandUnsupported", message: "7.3.0;7.2.0, 7.1.0" })).toBe(
    t.islandUnsupported("7.3.0", "7.2.0, 7.1.0"),
  )
  expect(errorText({ kind: "failed", message: "starting the game: denied" })).toBe(
    text.withReason(t.failed, "starting the game: denied"),
  )
})

it("reports which enhancements a start will apply", () => {
  expect(enhancements({ ...DEFAULT_LAUNCH_SETTINGS, skillCdEnabled: true })).toEqual([
    false,
    false,
    true,
  ])
})

it("names the reward of the day: today's once signed, else the next one", () => {
  const rewards = [
    { name: "Mora", count: 1000 },
    { name: "Primogems", count: 60 },
  ]
  const info = (isSign: boolean, totalSignDay: number) => ({
    isSign,
    totalSignDay,
    today: "2026-12-26",
    signCntMissed: 0,
  })
  expect(todaysReward({ outcome: null, info: info(false, 1), rewards })?.name).toBe("Primogems")
  expect(todaysReward({ outcome: "signed", info: info(true, 2), rewards })?.name).toBe("Primogems")
  expect(todaysReward({ outcome: null, info: info(false, 2), rewards })).toBeUndefined()
})

it("shows one block per material using every separator the plugin accepts", () => {
  expect(blacklistItems("alpha beta,gamma;delta|epsilon\nzeta")).toEqual([
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "zeta",
  ])
  expect(blacklistItems("  \n,;| ")).toEqual([])
})

it("records the Windows virtual-key code the game plugin compares with WM_KEYDOWN", () => {
  expect(virtualKeyFromEvent({ key: "k", code: "KeyK" })).toBe(0x4b)
  expect(virtualKeyFromEvent({ key: "@", code: "Digit2" })).toBe(0x32)
  expect(virtualKeyFromEvent({ key: "F9", code: "F9" })).toBe(0x78)
  expect(virtualKeyFromEvent({ key: "+", code: "NumpadAdd" })).toBe(0x6b)
  expect(virtualKeyFromEvent({ key: "7", code: "Numpad7" })).toBe(0x67)
  expect(virtualKeyFromEvent({ key: "Control", code: "ControlLeft" })).toBeNull()
  expect(virtualKeyFromEvent({ key: "Shift", code: "ShiftLeft" })).toBeNull()
  expect(virtualKeyName(0, "unset")).toBe("unset")
  expect(virtualKeyName(0x4b, "unset")).toBe("K")
  expect(virtualKeyName(0x78, "unset")).toBe("F9")
  expect(virtualKeyName(0x6b, "unset")).toBe("Num +")
})

it("says what the sign-in code is waiting for, by its phase", () => {
  expect(phaseLabel("loading")).toEqual({ tone: "idle", label: t.account.loading })
  expect(phaseLabel("waiting")).toEqual({ tone: "idle", label: t.account.waiting })
  expect(phaseLabel("scanned")).toEqual({ tone: "ok", label: t.account.scanned })
  expect(phaseLabel("expired")).toEqual({ tone: "bad", label: t.account.expired })
  expect(phaseLabel("idle")).toEqual({ tone: "idle", label: t.account.waiting })
})
