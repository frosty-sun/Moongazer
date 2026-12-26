// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import { text } from "@/i18n"
import { DEFAULT_LAUNCH_SETTINGS } from "@/lib/backend/toolbox"
import { todaysReward } from "./AccountCard"
import { errorText } from "./errors"
import { enhancements, missingContent, withDisplayMode } from "./LaunchHero"

const t = text.toolbox

it("says what a start needs in the player's words, keeping what only the backend knows", () => {
  expect(errorText({ kind: "notElevated", message: "not elevated" })).toBe(t.errors.notElevated)
  expect(errorText({ kind: "content", message: "Autopickup.dll" })).toBe(
    t.missing("Autopickup.dll"),
  )
  expect(errorText({ kind: "islandUnsupported", message: "7.3.0;7.2.0, 7.1.0" })).toBe(
    t.islandUnsupported("7.3.0", "7.2.0, 7.1.0"),
  )
  expect(errorText({ kind: "failed", message: "starting the game: denied" })).toBe(
    text.withReason(t.failed, "starting the game: denied"),
  )
})

it("lists the content the enabled enhancements need and the folder lacks", () => {
  const content = { fulltrust: true, islandVersions: ["7.2.0"], autopickup: false, displayCd: true }
  const game = { installedVersion: "7.2.0" }
  expect(missingContent([false, false, false], content, game)).toEqual([])
  const on = { ...DEFAULT_LAUNCH_SETTINGS, islandEnabled: true }
  expect(missingContent(enhancements(on), content, game)).toEqual([])
  expect(missingContent([true, true, false], content, game)).toEqual([t.content.autopickup])
  expect(missingContent([false, false, true], { ...content, fulltrust: false }, game)).toEqual([
    t.content.fulltrust,
  ])
  // A game mid-update has no version to match an Island DLL against.
  expect(missingContent([true, false, false], content, { installedVersion: null })).toEqual([
    t.content.island,
  ])
  expect(missingContent([true, false, false], null, game)).toEqual([])
})

it("turns the three display flags into one choice and back", () => {
  expect(withDisplayMode("borderless")).toEqual({
    fullscreen: false,
    borderless: true,
    exclusive: false,
  })
  expect(withDisplayMode("fullscreen").fullscreen).toBe(true)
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
