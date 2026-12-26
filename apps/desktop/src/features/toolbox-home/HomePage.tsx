// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { useEffect } from "react"
import { PageHeader } from "@/components/PageHeader"
import { StatusDot } from "@/components/StatusDot"
import { text } from "@/i18n"
import { onGameStatus } from "@/lib/backend/toolbox"
import { useToolboxStore } from "@/stores/toolboxStore"
import { AccountCard } from "./AccountCard"
import { LaunchHero } from "./LaunchHero"
import { SettingsCard } from "./SettingsCard"

const t = text.toolbox
/** The game may be started or ended elsewhere; its state is asked for now and then. */
const STATUS_POLL_MS = 15000

/**
 * The page the app opens on: starting the game with every launch option, and
 * the miHoYo BBS account with its sign-in beside it.
 */
export function HomePage() {
  useEffect(() => {
    const store = useToolboxStore.getState()
    // Once the state is read, a player without an account gets a code to scan at once.
    void store.load().then(() => {
      const { auth, qr } = useToolboxStore.getState()
      if (auth && !auth.account && qr === null) void useToolboxStore.getState().startQr()
    })
    const listener = onGameStatus(next => useToolboxStore.setState({ status: next }))
    const check = () => void useToolboxStore.getState().refreshStatus()
    window.addEventListener("focus", check)
    const poll = setInterval(() => {
      if (!document.hidden) check()
    }, STATUS_POLL_MS)
    return () => {
      clearInterval(poll)
      window.removeEventListener("focus", check)
      void listener.then(
        stop => stop(),
        () => {
          // Outside the app window there is nothing to listen to.
        },
      )
    }
  }, [])
  return (
    <div className="mx-auto flex max-w-[1240px] flex-col gap-4 p-6">
      <PageHeader title={t.title} sub={t.sub} slot={<Pills />} />
      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
        <div className="flex min-w-0 flex-col gap-4">
          <LaunchHero />
          <SettingsCard />
        </div>
        <div className="flex min-w-0 flex-col gap-4">
          <AccountCard />
        </div>
      </div>
    </div>
  )
}

const PILL =
  "flex h-7 items-center gap-2 rounded-full border border-border bg-surface px-3 text-[12px]"

/** The game's state and the administrator rights, as the header's two pills. */
function Pills() {
  const status = useToolboxStore(s => s.status)
  const elevated = useToolboxStore(s => s.status?.elevated ?? null)
  return (
    <>
      <span className={PILL}>
        <StatusDot
          tone={elevated === null ? "idle" : elevated ? "ok" : "warn"}
          className="text-[12px]"
        >
          {elevated === null
            ? t.status.unknown
            : elevated
              ? t.status.elevated
              : t.status.notElevated}
        </StatusDot>
      </span>
      <span className={PILL}>
        <StatusDot
          tone={status?.running ? "ok" : status?.launching ? "warn" : "idle"}
          className="text-[12px]"
        >
          {status?.running
            ? t.status.running
            : status?.launching
              ? t.status.starting
              : status === null
                ? t.status.unknown
                : t.status.stopped}
        </StatusDot>
      </span>
    </>
  )
}
