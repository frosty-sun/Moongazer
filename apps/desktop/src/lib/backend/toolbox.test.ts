// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { expect, it } from "vitest"
import {
  DEFAULT_LAUNCH_SETTINGS,
  parseAuthStatus,
  parseGameStatus,
  parseLaunchView,
  parseQrPoll,
  parseSigninOverview,
} from "./toolbox"

const GAME = {
  exePath: "D:\\Games\\Genshin Impact\\YuanShen.exe",
  gameDir: "D:\\Games\\Genshin Impact",
  isOversea: false,
  channel: 1,
  subChannel: 1,
  configVersion: "7.3.0",
  scriptVersion: "7.3.0",
  installedVersion: "7.3.0",
}

const VIEW = {
  config: {
    gamePath: GAME.exePath,
    advancedStartEnabled: false,
    advancedStartProgram: "",
    delayedOnGameLaunch: false,
    delayedPrograms: [{ name: "Music", path: "C:\\Music\\player.exe", delaySeconds: 5 }],
    launch: DEFAULT_LAUNCH_SETTINGS,
  },
  game: GAME,
  gameError: null,
  schemes: [{ id: "cn-official", label: "China / official", isOversea: false }],
}

it("reads a launch view with every setting, and refuses one without", () => {
  const view = parseLaunchView(VIEW)
  expect(view.config.launch).toEqual(DEFAULT_LAUNCH_SETTINGS)
  expect(view.config.delayedPrograms[0]?.delaySeconds).toBe(5)
  expect(view.game?.installedVersion).toBe("7.3.0")
  for (const key of ["targetFov", "resinCondensed", "bettergiPath", "combineMenuHotkey"] as const) {
    const { [key]: _dropped, ...launch } = DEFAULT_LAUNCH_SETTINGS
    expect(() => parseLaunchView({ ...VIEW, config: { ...VIEW.config, launch } })).toThrow(
      `launch setting ${key}`,
    )
  }
  expect(() =>
    parseLaunchView({ ...VIEW, config: { ...VIEW.config, delayedPrograms: [{ name: "x" }] } }),
  ).toThrow("delayed programs")
  expect(() => parseLaunchView({ ...VIEW, gameError: 3 })).toThrow("launch view")
  // No game yet is a state, not an error.
  expect(parseLaunchView({ ...VIEW, game: null, gameError: "no game" }).game).toBeNull()
})

it("reads the game status, the QR poll and the sign-in", () => {
  const idle = parseGameStatus({
    running: false,
    pid: 0,
    startedAt: null,
    launching: false,
    launchedHere: false,
    islandState: 0,
    message: "",
    elevated: true,
  })
  expect(idle.running).toBe(false)
  expect(parseGameStatus({ ...idle, running: null }).running).toBeNull()
  expect(() => parseGameStatus({ ...idle, pid: "12" })).toThrow("game status")

  expect(parseQrPoll({ status: "waiting", account: null }).status).toBe("waiting")
  expect(parseQrPoll({ status: "expired", account: null }).account).toBeNull()
  expect(() => parseQrPoll({ status: "confirmed", account: null })).toThrow("BBS account")
  const confirmed = parseQrPoll({
    status: "confirmed",
    account: {
      mid: "1",
      nickname: "Traveler",
      roles: [
        {
          gameUid: "100000001",
          region: "cn_gf01",
          nickname: "Traveler",
          level: 60,
          regionName: "Celestia",
          isChosen: true,
          gameBiz: "hk4e_cn",
        },
      ],
      selectedUid: "100000001",
      loggedInAt: 1,
    },
  })
  expect(confirmed.status).toBe("confirmed")
  expect(confirmed.account?.roles).toHaveLength(1)

  const status = parseAuthStatus({
    account: confirmed.account,
    signins: [{ gameUid: "100000001", day: "2026-12-26", totalDays: 128, checkedAt: 1 }],
  })
  expect(status.signins[0]?.totalDays).toBe(128)
  expect(parseAuthStatus({ account: null, signins: [] }).account).toBeNull()
  expect(() => parseAuthStatus({ account: null })).toThrow("BBS sign-in status")

  const overview = parseSigninOverview({
    outcome: "signed",
    info: { isSign: true, totalSignDay: 6, today: "2026-12-26", signCntMissed: 0 },
    rewards: [{ name: "Primogems", count: 60 }],
  })
  expect(overview.outcome).toBe("signed")
  expect(overview.rewards[0]?.name).toBe("Primogems")
  expect(parseSigninOverview({ ...overview, outcome: null }).outcome).toBeNull()
  expect(() => parseSigninOverview({ ...overview, outcome: "done" })).toThrow("BBS sign-in")
})
