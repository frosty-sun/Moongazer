// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

/**
 * The toolbox: the game's launch settings and status, the content loaded into
 * the game, and the miHoYo BBS sign-in. Every response is checked at runtime;
 * the shapes follow the Rust structs' camelCase.
 */

import { listen, type UnlistenFn } from "@tauri-apps/api/event"
import { call, isNullableString, isNumber, isOneOf, isRecord, protocolError } from "./shared"

const BOOLS = [
  "useHoyolabAccount",
  "bettergiEnabled",
  "autopickupEnabled",
  "autopickupStar1",
  "autopickupStar2",
  "autopickupStar3",
  "autopickupStar4",
  "autopickupArtifact",
  "autopickupCollectible",
  "skillCdEnabled",
  "skillCdSkill",
  "skillCdBurst",
  "skillCdCharge",
  "skillCdEnergy",
  "skillCdAlwaysIcon",
  "fullscreen",
  "borderless",
  "exclusive",
  "widthEnabled",
  "heightEnabled",
  "monitorEnabled",
  "platformEnabled",
  "usingTouchScreen",
  "islandEnabled",
  "fovEnabled",
  "disablePlayerPerspective",
  "disablePlayerDiveMosaic",
  "disableFog",
  "fpsEnabled",
  "backgroundFpsEnabled",
  "removeOpenTeamProgress",
  "enableInLevelClockPageSpeedUp",
  "hideQuestBanner",
  "disableEventCameraMove",
  "disableShowDamageText",
  "gamepadHotSwitchEnabled",
  "redirectCombineEntry",
  "weakMapCheck",
  "displayPaimon",
  "debugMode",
  "hidePlayerInfo",
  "hideGrass",
  "fastSkipTalk",
  "redirectCatherine",
  "legacyPaimonMenu",
  "resinOriginal",
  "resinPrimogem",
  "resinFragile",
  "resinTransient",
  "resinCondensed",
] as const
const STRINGS = [
  "scheme",
  "bettergiPath",
  "autopickupBlacklist1",
  "autopickupBlacklist2",
  "autopickupBlacklist3",
  "platformType",
] as const
const INTS = [
  "autopickupPreset",
  "screenWidth",
  "screenHeight",
  "monitor",
  "targetFps",
  "backgroundFps",
  "combineMenuHotkey",
] as const

export type LaunchSettings = { [K in (typeof BOOLS)[number]]: boolean } & {
  [K in (typeof STRINGS)[number]]: string
} & { [K in (typeof INTS)[number]]: number } & { targetFov: number }

/** The settings that are switches. */
export type BoolKey = {
  [K in keyof LaunchSettings]: LaunchSettings[K] extends boolean ? K : never
}[keyof LaunchSettings]

/** The defaults the Rust side gives a setting nothing is saved for. */
export const DEFAULT_LAUNCH_SETTINGS: LaunchSettings = {
  useHoyolabAccount: false,
  bettergiEnabled: false,
  autopickupEnabled: false,
  autopickupStar1: true,
  autopickupStar2: true,
  autopickupStar3: true,
  autopickupStar4: true,
  autopickupArtifact: true,
  autopickupCollectible: true,
  skillCdEnabled: false,
  skillCdSkill: true,
  skillCdBurst: true,
  skillCdCharge: true,
  skillCdEnergy: true,
  skillCdAlwaysIcon: false,
  fullscreen: true,
  borderless: false,
  exclusive: false,
  widthEnabled: true,
  heightEnabled: true,
  monitorEnabled: true,
  platformEnabled: false,
  usingTouchScreen: false,
  islandEnabled: false,
  fovEnabled: true,
  disablePlayerPerspective: true,
  disablePlayerDiveMosaic: false,
  disableFog: false,
  fpsEnabled: true,
  backgroundFpsEnabled: false,
  removeOpenTeamProgress: false,
  enableInLevelClockPageSpeedUp: false,
  hideQuestBanner: false,
  disableEventCameraMove: false,
  disableShowDamageText: false,
  gamepadHotSwitchEnabled: false,
  redirectCombineEntry: false,
  weakMapCheck: false,
  displayPaimon: false,
  debugMode: false,
  hidePlayerInfo: false,
  hideGrass: false,
  fastSkipTalk: false,
  redirectCatherine: false,
  legacyPaimonMenu: false,
  resinOriginal: true,
  resinPrimogem: true,
  resinFragile: true,
  resinTransient: true,
  resinCondensed: true,
  scheme: "",
  bettergiPath: "",
  autopickupBlacklist1: "",
  autopickupBlacklist2: "",
  autopickupBlacklist3: "",
  platformType: "PC",
  autopickupPreset: 1,
  screenWidth: 1920,
  screenHeight: 1080,
  monitor: 1,
  targetFps: 60,
  backgroundFps: 3,
  combineMenuHotkey: 0,
  targetFov: 45,
}

export type DelayedProgram = { name: string; path: string; delaySeconds: number }
export type LaunchConfig = {
  /** The game's exe; empty until found or picked. */
  gamePath: string
  advancedStartEnabled: boolean
  advancedStartProgram: string
  delayedOnGameLaunch: boolean
  delayedPrograms: DelayedProgram[]
  launch: LaunchSettings
}
export type Scheme = { id: string; label: string; isOversea: boolean }
export type GameView = {
  exePath: string
  gameDir: string
  isOversea: boolean
  channel: number
  subChannel: number
  /** Null for a game too old to say; `installedVersion` null mid-update. */
  configVersion: string | null
  scriptVersion: string | null
  installedVersion: string | null
}
export type LaunchView = {
  config: LaunchConfig
  game: GameView | null
  /** Why the saved path is not the game, in the backend's words. */
  gameError: string | null
  schemes: Scheme[]
}
export type GameStatus = {
  /** Null until the first scan. */
  running: boolean | null
  pid: number
  startedAt: number | null
  launching: boolean
  launchedHere: boolean
  /** The Island DLL's state; 0 when not loaded. */
  islandState: number
  message: string
  elevated: boolean
}
export type LaunchOutcome = { pid: number; injected: boolean }
export type ContentStatus = {
  dir: string
  fulltrust: boolean
  islandVersions: string[]
  autopickup: boolean
  displayCd: boolean
}

function parseSettings(value: unknown): LaunchSettings {
  if (!isRecord(value)) throw protocolError("launch settings")
  for (const key of BOOLS)
    if (typeof value[key] !== "boolean") throw protocolError(`launch setting ${key}`)
  for (const key of STRINGS)
    if (typeof value[key] !== "string") throw protocolError(`launch setting ${key}`)
  for (const key of [...INTS, "targetFov"])
    if (typeof value[key] !== "number") throw protocolError(`launch setting ${key}`)
  return value as LaunchSettings
}

function parsePrograms(value: unknown): DelayedProgram[] {
  if (
    !Array.isArray(value) ||
    !value.every(
      p =>
        isRecord(p) &&
        typeof p.name === "string" &&
        typeof p.path === "string" &&
        isNumber(p.delaySeconds),
    )
  )
    throw protocolError("delayed programs")
  return value.map(p => ({ name: p.name, path: p.path, delaySeconds: p.delaySeconds }))
}

export function parseGame(value: unknown): GameView | null {
  if (value === null) return null
  if (
    isRecord(value) &&
    typeof value.exePath === "string" &&
    typeof value.gameDir === "string" &&
    typeof value.isOversea === "boolean" &&
    isNumber(value.channel) &&
    isNumber(value.subChannel) &&
    isNullableString(value.configVersion) &&
    isNullableString(value.scriptVersion) &&
    isNullableString(value.installedVersion)
  ) {
    return {
      exePath: value.exePath,
      gameDir: value.gameDir,
      isOversea: value.isOversea,
      channel: value.channel,
      subChannel: value.subChannel,
      configVersion: value.configVersion,
      scriptVersion: value.scriptVersion,
      installedVersion: value.installedVersion,
    }
  }
  throw protocolError("game")
}

export function parseLaunchView(value: unknown): LaunchView {
  const config = isRecord(value) ? value.config : undefined
  if (
    isRecord(value) &&
    isRecord(config) &&
    typeof config.gamePath === "string" &&
    typeof config.advancedStartEnabled === "boolean" &&
    typeof config.advancedStartProgram === "string" &&
    typeof config.delayedOnGameLaunch === "boolean" &&
    isNullableString(value.gameError) &&
    Array.isArray(value.schemes) &&
    value.schemes.every(
      s =>
        isRecord(s) &&
        typeof s.id === "string" &&
        typeof s.label === "string" &&
        typeof s.isOversea === "boolean",
    )
  ) {
    return {
      config: {
        gamePath: config.gamePath,
        advancedStartEnabled: config.advancedStartEnabled,
        advancedStartProgram: config.advancedStartProgram,
        delayedOnGameLaunch: config.delayedOnGameLaunch,
        delayedPrograms: parsePrograms(config.delayedPrograms),
        launch: parseSettings(config.launch),
      },
      game: parseGame(value.game),
      gameError: value.gameError,
      schemes: value.schemes.map(s => ({ id: s.id, label: s.label, isOversea: s.isOversea })),
    }
  }
  throw protocolError("launch view")
}

export function parseGameStatus(value: unknown): GameStatus {
  if (
    isRecord(value) &&
    (value.running === null || typeof value.running === "boolean") &&
    isNumber(value.pid) &&
    (value.startedAt === null || isNumber(value.startedAt)) &&
    typeof value.launching === "boolean" &&
    typeof value.launchedHere === "boolean" &&
    isNumber(value.islandState) &&
    typeof value.message === "string" &&
    typeof value.elevated === "boolean"
  ) {
    return {
      running: value.running,
      pid: value.pid,
      startedAt: value.startedAt,
      launching: value.launching,
      launchedHere: value.launchedHere,
      islandState: value.islandState,
      message: value.message,
      elevated: value.elevated,
    }
  }
  throw protocolError("game status")
}

export function parseContent(value: unknown): ContentStatus {
  if (
    isRecord(value) &&
    typeof value.dir === "string" &&
    typeof value.fulltrust === "boolean" &&
    Array.isArray(value.islandVersions) &&
    value.islandVersions.every(v => typeof v === "string") &&
    typeof value.autopickup === "boolean" &&
    typeof value.displayCd === "boolean"
  )
    return {
      dir: value.dir,
      fulltrust: value.fulltrust,
      islandVersions: value.islandVersions,
      autopickup: value.autopickup,
      displayCd: value.displayCd,
    }
  throw protocolError("content status")
}

function parseOutcome(value: unknown): LaunchOutcome {
  if (isRecord(value) && isNumber(value.pid) && typeof value.injected === "boolean")
    return { pid: value.pid, injected: value.injected }
  throw protocolError("launch outcome")
}

export async function getLaunchSettings() {
  return parseLaunchView(await call("toolbox_launch_settings_get"))
}

export async function saveLaunchSettings(config: LaunchConfig) {
  return parseLaunchView(await call("toolbox_launch_settings_save", { config }))
}

/** Finds the game on this computer and saves its path; null when none was found. */
export async function locateGame() {
  return parseGame(await call("toolbox_game_locate"))
}

/** A file dialog for the game's exe; null when cancelled. */
export async function chooseGame() {
  return parseGame(await call("toolbox_game_choose"))
}

export async function getGameStatus() {
  return parseGameStatus(await call("toolbox_game_status"))
}

export async function launchGame() {
  return parseOutcome(await call("toolbox_game_launch"))
}

export async function stopGame() {
  await call("toolbox_game_stop")
}

export async function getContentStatus() {
  return parseContent(await call("toolbox_content_status"))
}

/** A folder dialog for the content files; what is there afterwards, cancelled or not. */
export async function importContent() {
  return parseContent(await call("toolbox_content_import"))
}

export function onGameStatus(handler: (status: GameStatus) => void): Promise<UnlistenFn> {
  return listen<unknown>("toolbox-game-status", event => handler(parseGameStatus(event.payload)))
}

export type Role = {
  gameUid: string
  region: string
  nickname: string
  level: number
  regionName: string
  isChosen: boolean
  gameBiz: string
}
export type Account = {
  mid: string
  nickname: string
  roles: Role[]
  selectedUid: string | null
  /** Unix milliseconds. */
  loggedInAt: number
}
export type SigninRecord = {
  gameUid: string
  /** The day signed; empty when the role had not signed. */
  day: string
  totalDays: number
  /** Unix milliseconds. */
  checkedAt: number
}
export type AuthStatus = { account: Account | null; signins: SigninRecord[] }
export type QrStart = { url: string; ticket: string }
export const QR_STATES = ["waiting", "scanned", "expired", "confirmed"] as const
export type QrState = (typeof QR_STATES)[number]
export type QrPoll = { status: QrState; account: Account | null }
export type SignInfo = {
  isSign: boolean
  totalSignDay: number
  today: string
  signCntMissed: number
}
export type SignReward = { name: string; count: number }
export type SigninOverview = {
  outcome: "signed" | "alreadySigned" | null
  info: SignInfo
  rewards: SignReward[]
}

function parseRole(value: unknown): Role {
  if (
    isRecord(value) &&
    typeof value.gameUid === "string" &&
    typeof value.region === "string" &&
    typeof value.nickname === "string" &&
    isNumber(value.level) &&
    typeof value.regionName === "string" &&
    typeof value.isChosen === "boolean" &&
    typeof value.gameBiz === "string"
  )
    return {
      gameUid: value.gameUid,
      region: value.region,
      nickname: value.nickname,
      level: value.level,
      regionName: value.regionName,
      isChosen: value.isChosen,
      gameBiz: value.gameBiz,
    }
  throw protocolError("BBS role")
}

export function parseAccount(value: unknown): Account {
  if (
    isRecord(value) &&
    typeof value.mid === "string" &&
    typeof value.nickname === "string" &&
    Array.isArray(value.roles) &&
    isNullableString(value.selectedUid) &&
    isNumber(value.loggedInAt)
  )
    return {
      mid: value.mid,
      nickname: value.nickname,
      roles: value.roles.map(parseRole),
      selectedUid: value.selectedUid,
      loggedInAt: value.loggedInAt,
    }
  throw protocolError("BBS account")
}

export function parseAuthStatus(value: unknown): AuthStatus {
  if (
    isRecord(value) &&
    Array.isArray(value.signins) &&
    value.signins.every(
      s =>
        isRecord(s) &&
        typeof s.gameUid === "string" &&
        typeof s.day === "string" &&
        isNumber(s.totalDays) &&
        isNumber(s.checkedAt),
    )
  )
    return {
      account: value.account === null ? null : parseAccount(value.account),
      signins: value.signins.map(s => ({
        gameUid: s.gameUid,
        day: s.day,
        totalDays: s.totalDays,
        checkedAt: s.checkedAt,
      })),
    }
  throw protocolError("BBS sign-in status")
}

export function parseQrStart(value: unknown): QrStart {
  if (isRecord(value) && typeof value.url === "string" && typeof value.ticket === "string")
    return { url: value.url, ticket: value.ticket }
  throw protocolError("QR code")
}

export function parseQrPoll(value: unknown): QrPoll {
  if (isRecord(value) && isOneOf(QR_STATES, value.status)) {
    if (value.status === "confirmed")
      return { status: value.status, account: parseAccount(value.account) }
    if (value.account === null) return { status: value.status, account: null }
  }
  throw protocolError("QR code state")
}

export function parseSigninOverview(value: unknown): SigninOverview {
  const info = isRecord(value) ? value.info : undefined
  if (
    isRecord(value) &&
    (value.outcome === null || value.outcome === "signed" || value.outcome === "alreadySigned") &&
    isRecord(info) &&
    typeof info.isSign === "boolean" &&
    isNumber(info.totalSignDay) &&
    typeof info.today === "string" &&
    isNumber(info.signCntMissed) &&
    Array.isArray(value.rewards) &&
    value.rewards.every(r => isRecord(r) && typeof r.name === "string" && isNumber(r.count))
  )
    return {
      outcome: value.outcome,
      info: {
        isSign: info.isSign,
        totalSignDay: info.totalSignDay,
        today: info.today,
        signCntMissed: info.signCntMissed,
      },
      rewards: value.rewards.map(r => ({ name: r.name, count: r.count })),
    }
  throw protocolError("BBS sign-in")
}

export async function getAuthStatus() {
  return parseAuthStatus(await call("toolbox_auth_status"))
}

export async function startQr() {
  return parseQrStart(await call("toolbox_qr_start"))
}

export async function pollQr(ticket: string) {
  return parseQrPoll(await call("toolbox_qr_poll", { ticket }))
}

export async function loginCookie(cookie: string) {
  return parseAuthStatus(await call("toolbox_login_cookie", { cookie }))
}

export async function logout() {
  await call("toolbox_logout")
}

export async function selectRole(gameUid: string) {
  return parseAuthStatus(await call("toolbox_select_role", { gameUid }))
}

export async function signin() {
  return parseSigninOverview(await call("toolbox_signin"))
}

export async function refreshSignin() {
  return parseSigninOverview(await call("toolbox_refresh_signin_info"))
}
