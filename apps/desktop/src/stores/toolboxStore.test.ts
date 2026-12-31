// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  DEFAULT_LAUNCH_SETTINGS,
  getAuthStatus,
  getGameStatus,
  getLaunchSettings,
  type LaunchView,
  launchGame,
  pollQr,
  refreshSignin,
  saveLaunchSettings,
  signin,
  startQr,
} from "@/lib/backend/toolbox"
import { msUntilNextSigninDay, useToolboxStore } from "./toolboxStore"

vi.mock("@/lib/backend/toolbox", async (original: () => Promise<Record<string, unknown>>) => ({
  ...(await original()),
  chooseGame: vi.fn(),
  getAuthStatus: vi.fn(),
  getGameStatus: vi.fn(),
  getLaunchSettings: vi.fn(),
  launchGame: vi.fn(),
  locateGame: vi.fn(),
  loginCookie: vi.fn(),
  logout: vi.fn(),
  pollQr: vi.fn(),
  refreshSignin: vi.fn(),
  saveLaunchSettings: vi.fn(),
  selectRole: vi.fn(),
  signin: vi.fn(),
  startQr: vi.fn(),
  stopGame: vi.fn(),
}))

const get = useToolboxStore.getState
const view = () =>
  ({
    config: {
      gamePath: "",
      advancedStartEnabled: false,
      advancedStartProgram: "",
      delayedOnGameLaunch: false,
      delayedPrograms: [],
      launch: { ...DEFAULT_LAUNCH_SETTINGS },
    },
    game: null,
    gameError: null,
    schemes: [],
  }) satisfies LaunchView

beforeEach(() => {
  vi.resetAllMocks()
  useToolboxStore.setState(useToolboxStore.getInitialState(), true)
})

afterEach(() => {
  vi.useRealTimers()
})

it("saves each change at once, and the newest reply settles the draft", async () => {
  vi.mocked(getLaunchSettings).mockResolvedValue(view())
  await get().load()
  expect(get().draft?.launch.targetFps).toBe(60)
  // The backend clamps 9999 to 2000; its reply is what the draft becomes.
  vi.mocked(saveLaunchSettings).mockImplementation(async config => {
    const launch = { ...config.launch, targetFps: Math.min(config.launch.targetFps, 2000) }
    return { ...view(), config: { ...config, launch } }
  })
  const draft = () => get().draft?.launch ?? DEFAULT_LAUNCH_SETTINGS
  get().change({ launch: { ...draft(), targetFps: 120 } })
  get().change({ launch: { ...draft(), targetFps: 9999 } })
  await vi.waitFor(() => expect(get().saving).toBe(false))
  expect(vi.mocked(saveLaunchSettings)).toHaveBeenCalledTimes(2)
  expect(get().draft?.launch.targetFps).toBe(2000)
  expect(get().saveError).toBeNull()
  expect(get().view?.config.launch.targetFov).toBe(45)
})

it("keeps a failed save on the page, and the next one clears it", async () => {
  vi.mocked(getLaunchSettings).mockResolvedValue(view())
  await get().load()
  vi.mocked(saveLaunchSettings).mockRejectedValueOnce(new Error("disk"))
  get().change({ gamePath: "D:\\Games\\YuanShen.exe" })
  await vi.waitFor(() => expect(get().saveError).not.toBeNull())
  expect(get().saveError?.kind).toBe("unknown")
  vi.mocked(saveLaunchSettings).mockResolvedValue({
    ...view(),
    config: { ...view().config, gamePath: "x" },
  })
  get().change({ gamePath: "x" })
  await vi.waitFor(() => expect(get().saveError).toBeNull())
})

it("shows why a start failed, with the Island versions the backend named", async () => {
  vi.mocked(getGameStatus).mockResolvedValue({
    running: false,
    pid: 0,
    startedAt: null,
    launching: false,
    launchedHere: false,
    islandState: 0,
    message: "",
    elevated: false,
  })
  await get().refreshStatus()
  vi.mocked(launchGame).mockRejectedValue({
    kind: "islandUnsupported",
    message: { installed: "7.3.0", available: ["7.2.0", "7.1.0"] },
  })
  await get().launch()
  expect(get().launchError).toEqual({
    kind: "islandUnsupported",
    message: "7.3.0;7.2.0, 7.1.0",
  })
  expect(get().launching).toBe(false)
  vi.mocked(launchGame).mockRejectedValue({ kind: "notElevated", message: "not elevated" })
  await get().launch()
  expect(get().launchError?.kind).toBe("notElevated")
})

it("signs in only when asked and only when the day is not signed yet", async () => {
  vi.mocked(refreshSignin).mockResolvedValue({
    outcome: null,
    info: { isSign: false, totalSignDay: 5, today: "2026-12-26", signCntMissed: 0 },
    rewards: [],
  })
  await get().checkSignin(false)
  expect(vi.mocked(signin)).not.toHaveBeenCalled()
  expect(get().overview?.info.isSign).toBe(false)
  vi.mocked(signin).mockResolvedValue({
    outcome: "signed",
    info: { isSign: true, totalSignDay: 6, today: "2026-12-26", signCntMissed: 0 },
    rewards: [],
  })
  await get().checkSignin(true)
  expect(vi.mocked(signin)).toHaveBeenCalledOnce()
  expect(get().overview?.outcome).toBe("signed")
  // The server now says the day is signed, so asking again does not sign again.
  vi.mocked(refreshSignin).mockResolvedValue({
    outcome: null,
    info: { isSign: true, totalSignDay: 6, today: "2026-12-26", signCntMissed: 0 },
    rewards: [],
  })
  await get().checkSignin(true)
  expect(vi.mocked(signin)).toHaveBeenCalledOnce()
  vi.mocked(refreshSignin).mockRejectedValue({ kind: "loginExpired", message: "expired" })
  await get().checkSignin(false)
  expect(get().signinError?.kind).toBe("loginExpired")
  expect(get().signinBusy).toBe(false)
})

it("auto signs in again just after midnight while the app stays open", async () => {
  vi.useFakeTimers()
  vi.setSystemTime(new Date(2026, 11, 31, 23, 59, 50))
  useToolboxStore.setState({ autoSignin: true })
  const account = {
    mid: "1",
    nickname: "Traveler",
    roles: [],
    selectedUid: null,
    loggedInAt: 1,
  }
  vi.mocked(getAuthStatus).mockResolvedValue({ account, signins: [] })
  vi.mocked(refreshSignin).mockResolvedValueOnce({
    outcome: null,
    info: { isSign: true, totalSignDay: 1, today: "2026-12-31", signCntMissed: 0 },
    rewards: [],
  })
  vi.mocked(signin).mockResolvedValue({
    outcome: "signed",
    info: { isSign: true, totalSignDay: 2, today: "2027-01-01", signCntMissed: 0 },
    rewards: [],
  })
  await get().loadAuth()
  expect(vi.mocked(signin)).not.toHaveBeenCalled()
  expect(msUntilNextSigninDay(new Date(2026, 11, 31, 23, 59, 50))).toBe(11_500)
  vi.mocked(refreshSignin).mockResolvedValue({
    outcome: null,
    info: { isSign: false, totalSignDay: 1, today: "2027-01-01", signCntMissed: 0 },
    rewards: [],
  })
  await vi.advanceTimersByTimeAsync(11_500)
  expect(vi.mocked(signin)).toHaveBeenCalledOnce()
  expect(get().overview?.info.today).toBe("2027-01-01")
  expect(get().signinError).toBeNull()
})

it("asks about the code until it is confirmed, then reads the account", async () => {
  vi.useFakeTimers()
  const account = {
    mid: "1",
    nickname: "Traveler",
    roles: [],
    selectedUid: null,
    loggedInAt: 1,
  }
  vi.mocked(startQr).mockResolvedValue({ url: "https://example.com/qr", ticket: "t" })
  vi.mocked(pollQr)
    .mockResolvedValueOnce({ status: "waiting", account: null })
    .mockResolvedValueOnce({ status: "scanned", account: null })
    .mockResolvedValueOnce({ status: "confirmed", account })
  vi.mocked(getAuthStatus).mockResolvedValue({ account, signins: [] })
  vi.mocked(refreshSignin).mockResolvedValue({
    outcome: null,
    info: { isSign: true, totalSignDay: 1, today: "2026-12-26", signCntMissed: 0 },
    rewards: [],
  })
  void get().startQr()
  await vi.advanceTimersByTimeAsync(0)
  expect(get().qr?.url).toBe("https://example.com/qr")
  expect(get().qrPhase).toBe("waiting")
  await vi.advanceTimersByTimeAsync(2000)
  expect(get().qrPhase).toBe("waiting")
  await vi.advanceTimersByTimeAsync(2000)
  expect(get().qrPhase).toBe("scanned")
  await vi.advanceTimersByTimeAsync(2000)
  expect(get().qrPhase).toBe("idle")
  expect(get().qr).toBeNull()
  expect(get().auth?.account?.nickname).toBe("Traveler")
  expect(vi.mocked(pollQr)).toHaveBeenCalledTimes(3)
})

it("stops asking about a code once it expired or the player moved on", async () => {
  vi.useFakeTimers()
  vi.mocked(startQr).mockResolvedValue({ url: "https://example.com/qr", ticket: "t" })
  vi.mocked(pollQr).mockResolvedValue({ status: "waiting", account: null })
  void get().startQr()
  await vi.advanceTimersByTimeAsync(0)
  get().stopQr()
  await vi.advanceTimersByTimeAsync(6000)
  expect(vi.mocked(pollQr)).not.toHaveBeenCalled()
  expect(get().qrPhase).toBe("idle")
  vi.mocked(pollQr).mockResolvedValue({ status: "expired", account: null })
  void get().startQr()
  await vi.advanceTimersByTimeAsync(2000)
  expect(get().qrPhase).toBe("expired")
  await vi.advanceTimersByTimeAsync(6000)
  expect(vi.mocked(pollQr)).toHaveBeenCalledOnce()
})
