// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import { text } from "@/i18n"
import { DEFAULT_LAUNCH_SETTINGS } from "@/lib/backend/toolbox"
import { phaseLabel, todaysReward } from "./AccountCard"
import { blacklistItems } from "./EnhanceTabs"
import { errorText } from "./errors"
import { enhancements } from "./LaunchHero"

const t = text.toolbox

it("says what a start needs in the player's words, keeping what only the backend knows", () => {
  expect(errorText({ kind: "notElevated", message: "not elevated" })).toBe(t.errors.notElevated)
  expect(errorText({ kind: "content", message: "CitlaliIsland_0.1.2.dll" })).toBe(
    t.missing("CitlaliIsland_0.1.2.dll"),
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

it("says what the sign-in code is waiting for, by its phase", () => {
  expect(phaseLabel("loading")).toEqual({ tone: "idle", label: t.account.loading })
  expect(phaseLabel("waiting")).toEqual({ tone: "idle", label: t.account.waiting })
  expect(phaseLabel("scanned")).toEqual({ tone: "ok", label: t.account.scanned })
  expect(phaseLabel("expired")).toEqual({ tone: "bad", label: t.account.expired })
  expect(phaseLabel("idle")).toEqual({ tone: "idle", label: t.account.waiting })
})
