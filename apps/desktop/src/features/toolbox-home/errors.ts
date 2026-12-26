// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { text } from "@/i18n"
import type { ToolboxError } from "@/stores/toolboxStore"

const t = text.toolbox
const e = t.errors

/**
 * What a toolbox error means to the player. The backend's own words are
 * shown only where they say something no message here can: which file is
 * missing, what the server said.
 */
export function errorText(error: ToolboxError): string {
  switch (error.kind) {
    case "storage":
      return e.storage
    case "corrupt":
      return e.corrupt
    case "notElevated":
      return e.notElevated
    case "alreadyRunning":
      return e.alreadyRunning
    case "launching":
      return e.launching
    case "noGame":
      return e.noGame
    case "notLaunched":
      return e.notLaunched
    case "notSupported":
      return e.notSupported
    case "notLoggedIn":
      return e.notLoggedIn
    case "noRole":
      return e.noRole
    case "loginExpired":
      return e.loginExpired
    case "riskCheck":
      return e.riskCheck
    case "invalidCookie":
      return e.invalidCookie
    case "qrExpired":
      return e.qrExpired
    case "request":
      return e.request
    case "content":
      return t.missing(error.message)
    case "islandUnsupported": {
      const [installed = "", available = ""] = error.message.split(";")
      return t.islandUnsupported(installed, available || "—")
    }
    case "remote":
    case "account":
    case "failed":
      return text.withReason(t.failed, error.message)
    default:
      return text.withReason(t.failed, error.message)
  }
}

/** The error of a failed start, in a bar: the content and elevation ones say what to do. */
export function needsElevation(error: ToolboxError | null) {
  return error?.kind === "notElevated"
}

export function needsContent(error: ToolboxError | null) {
  return error?.kind === "content"
}
