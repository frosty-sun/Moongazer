// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { create } from "zustand"
import { toBackendError } from "@/lib/backend"
import {
  type AuthStatus,
  type ContentStatus,
  chooseGame,
  type GameStatus,
  getAuthStatus,
  getContentStatus,
  getGameStatus,
  getLaunchSettings,
  importContent,
  type LaunchConfig,
  type LaunchView,
  launchGame,
  locateGame,
  loginCookie,
  logout,
  pollQr,
  refreshSignin,
  type SigninOverview,
  saveLaunchSettings,
  selectRole,
  signin,
  startQr,
  stopGame,
} from "@/lib/backend/toolbox"
import { readStored, writeStored } from "@/lib/storage"

export type ToolboxError = { kind: string; message: string }
export type QrPhase = "idle" | "loading" | "waiting" | "scanned" | "expired"

const AUTO_SIGNIN = "moongazer:toolbox:autoSignin"
/** How often the sign-in code is asked about while it waits for the phone. */
const QR_POLL_MS = 2000

export function failure(error: unknown): ToolboxError {
  // The Island DLL lookup says which version is installed and which DLLs there are; the page shows both.
  if (
    typeof error === "object" &&
    error !== null &&
    "kind" in error &&
    error.kind === "islandUnsupported" &&
    "message" in error &&
    typeof error.message === "object" &&
    error.message !== null &&
    "installed" in error.message
  ) {
    const detail = error.message as { installed?: unknown; available?: unknown }
    const available = Array.isArray(detail.available) ? detail.available.map(String) : []
    const installed = typeof detail.installed === "string" ? detail.installed : ""
    return { kind: "islandUnsupported", message: `${installed};${available.join(", ")}` }
  }
  const { kind, message } = toBackendError(error)
  return { kind, message }
}

type Change = Partial<LaunchConfig> | ((draft: LaunchConfig) => LaunchConfig)

type ToolboxState = {
  /** Null until read; `draft` is what the page edits and `view` what the backend last said. */
  view: LaunchView | null
  draft: LaunchConfig | null
  loadError: ToolboxError | null
  /** Saves under way: a reply is taken only when it is the newest. */
  saving: boolean
  saveError: ToolboxError | null
  status: GameStatus | null
  statusError: ToolboxError | null
  content: ContentStatus | null
  contentError: ToolboxError | null
  launching: boolean
  launchError: ToolboxError | null
  stopping: boolean
  stopError: ToolboxError | null
  /** Finding the game: automatically ("locate") or in a dialog ("choose"). */
  finding: "locate" | "choose" | null
  findError: ToolboxError | null
  importing: boolean
  auth: AuthStatus | null
  authError: ToolboxError | null
  /** Null without a code asked for. */
  qr: { url: string; ticket: string } | null
  qrPhase: QrPhase
  qrError: ToolboxError | null
  overview: SigninOverview | null
  signinBusy: boolean
  signinError: ToolboxError | null
  autoSignin: boolean

  load: () => Promise<void>
  change: (change: Change) => void
  refreshStatus: () => Promise<void>
  refreshContent: () => Promise<void>
  launch: () => Promise<void>
  stop: () => Promise<void>
  locate: () => Promise<void>
  choose: () => Promise<void>
  importContent: () => Promise<void>
  loadAuth: () => Promise<void>
  startQr: () => Promise<void>
  stopQr: () => void
  cookieLogin: (cookie: string) => Promise<boolean>
  logout: () => Promise<void>
  selectRole: (gameUid: string) => Promise<void>
  /** Reads the sign-in state, signing in first when asked and still due. */
  checkSignin: (sign: boolean) => Promise<void>
  setAutoSignin: (on: boolean) => void
}

let saves = 0
let qrRun = 0
let qrTimer: ReturnType<typeof setTimeout> | undefined

export const useToolboxStore = create<ToolboxState>((set, get) => ({
  view: null,
  draft: null,
  loadError: null,
  saving: false,
  saveError: null,
  status: null,
  statusError: null,
  content: null,
  contentError: null,
  launching: false,
  launchError: null,
  stopping: false,
  stopError: null,
  finding: null,
  findError: null,
  importing: false,
  auth: null,
  authError: null,
  qr: null,
  qrPhase: "idle",
  qrError: null,
  overview: null,
  signinBusy: false,
  signinError: null,
  autoSignin: readStored(AUTO_SIGNIN) === "on",

  async load() {
    try {
      const view = await getLaunchSettings()
      set({ view, draft: view.config, loadError: null })
    } catch (e) {
      set({ loadError: failure(e) })
    }
    await Promise.all([get().refreshStatus(), get().refreshContent(), get().loadAuth()])
  },

  change(change) {
    const { draft } = get()
    if (!draft) return
    const next = typeof change === "function" ? change(draft) : { ...draft, ...change }
    const id = ++saves
    set({ draft: next, saving: true, saveError: null })
    void saveLaunchSettings(next)
      .then(view => {
        // A newer edit is still out: its reply decides the draft, not this one.
        if (id === saves) set({ draft: view.config, saving: false })
        set({ view })
      })
      .catch(e => {
        if (id === saves) set({ saving: false, saveError: failure(e) })
      })
  },

  async refreshStatus() {
    try {
      set({ status: await getGameStatus(), statusError: null })
    } catch (e) {
      set({ statusError: failure(e) })
    }
  },

  async refreshContent() {
    try {
      set({ content: await getContentStatus(), contentError: null })
    } catch (e) {
      set({ contentError: failure(e) })
    }
  },

  async launch() {
    if (get().launching || get().status?.running) return
    set({ launching: true, launchError: null })
    try {
      await launchGame()
    } catch (e) {
      set({ launchError: failure(e) })
    } finally {
      set({ launching: false })
      await get().refreshStatus()
    }
  },

  async stop() {
    if (get().stopping) return
    set({ stopping: true, stopError: null })
    try {
      await stopGame()
    } catch (e) {
      set({ stopError: failure(e) })
    } finally {
      set({ stopping: false })
      await get().refreshStatus()
    }
  },

  async locate() {
    if (get().finding) return
    set({ finding: "locate", findError: null })
    try {
      const game = await locateGame()
      if (game) set(withGame(get(), game))
      else set({ findError: { kind: "notFound", message: "" } })
    } catch (e) {
      set({ findError: failure(e) })
    } finally {
      set({ finding: null })
    }
  },

  async choose() {
    if (get().finding) return
    set({ finding: "choose", findError: null })
    try {
      const game = await chooseGame()
      if (game) set(withGame(get(), game))
    } catch (e) {
      set({ findError: failure(e) })
    } finally {
      set({ finding: null })
    }
  },

  async importContent() {
    if (get().importing) return
    set({ importing: true })
    try {
      set({ content: await importContent(), contentError: null })
    } catch (e) {
      set({ contentError: failure(e) })
    } finally {
      set({ importing: false })
    }
  },

  async loadAuth() {
    try {
      const auth = await getAuthStatus()
      set({ auth, authError: null })
      if (auth.account) await get().checkSignin(get().autoSignin)
    } catch (e) {
      set({ authError: failure(e) })
    }
  },

  async startQr() {
    const id = ++qrRun
    clearTimeout(qrTimer)
    set({ qrPhase: "loading", qrError: null })
    try {
      const qr = await startQr()
      if (id !== qrRun) return
      set({ qr, qrPhase: "waiting" })
      const poll = async () => {
        if (id !== qrRun) return
        try {
          const result = await pollQr(qr.ticket)
          if (id !== qrRun) return
          if (result.status === "waiting" || result.status === "scanned") {
            set({ qrPhase: result.status })
            qrTimer = setTimeout(() => void poll(), QR_POLL_MS)
          } else if (result.status === "expired") {
            set({ qrPhase: "expired" })
          } else {
            ++qrRun
            set({ qr: null, qrPhase: "idle", overview: null })
            await get().loadAuth()
          }
        } catch (e) {
          if (id !== qrRun) return
          const failed = failure(e)
          set(failed.kind === "qrExpired" ? { qrPhase: "expired" } : { qrError: failed })
        }
      }
      qrTimer = setTimeout(() => void poll(), QR_POLL_MS)
    } catch (e) {
      if (id === qrRun) set({ qrPhase: "idle", qrError: failure(e) })
    }
  },

  stopQr() {
    ++qrRun
    clearTimeout(qrTimer)
    set({ qr: null, qrPhase: "idle", qrError: null })
  },

  async cookieLogin(cookie) {
    set({ authError: null })
    try {
      ++qrRun
      clearTimeout(qrTimer)
      set({ auth: await loginCookie(cookie), qr: null, qrPhase: "idle", overview: null })
      await get().checkSignin(get().autoSignin)
      return true
    } catch (e) {
      set({ authError: failure(e) })
      return false
    }
  },

  async logout() {
    try {
      await logout()
      set({ auth: { account: null, signins: [] }, overview: null, authError: null })
    } catch (e) {
      set({ authError: failure(e) })
    }
  },

  async selectRole(gameUid) {
    try {
      set({ auth: await selectRole(gameUid), overview: null, authError: null })
      await get().checkSignin(false)
    } catch (e) {
      set({ authError: failure(e) })
    }
  },

  async checkSignin(sign) {
    if (get().signinBusy) return
    set({ signinBusy: true, signinError: null })
    try {
      let overview = await refreshSignin()
      if (sign && !overview.info.isSign) overview = await signin()
      set({ overview })
    } catch (e) {
      set({ signinError: failure(e) })
    } finally {
      set({ signinBusy: false })
    }
  },

  setAutoSignin(on) {
    writeStored(AUTO_SIGNIN, on ? "on" : "off")
    set({ autoSignin: on })
  },
}))

/** The game as the backend read it, in the view and in the draft; the path is saved there already. */
function withGame(
  state: Pick<ToolboxState, "view" | "draft">,
  game: LaunchView["game"] & { exePath: string },
) {
  const view = state.view && {
    ...state.view,
    game,
    gameError: null,
    config: { ...state.view.config, gamePath: game.exePath },
  }
  const draft = state.draft && { ...state.draft, gamePath: game.exePath }
  return { view, draft }
}
