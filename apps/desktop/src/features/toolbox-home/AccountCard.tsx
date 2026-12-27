// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { AlertDialog, Button, toast } from "@heroui/react"
import { CalendarCheck, LoaderCircle, LogOut, QrCode as QrIcon, RefreshCw } from "lucide-react"
import { useEffect, useState } from "react"
import { CardHeader } from "@/components/CardHeader"
import { LabeledSelect } from "@/components/LabeledSelect"
import { Notice } from "@/components/Notice"
import { QrCode } from "@/components/QrCode"
import { StatusDot, type Tone } from "@/components/StatusDot"
import { Switch } from "@/components/Switch"
import { Tip } from "@/components/Tip"
import { text } from "@/i18n"
import type { Account, SigninOverview } from "@/lib/backend/toolbox"
import { formatDateTime } from "@/lib/format"
import { type QrPhase, useToolboxStore } from "@/stores/toolboxStore"
import { CookieDialog } from "./CookieDialog"
import { errorText } from "./errors"

const a = text.toolbox.account
const PANE = "rounded-[12px] border border-border bg-surface-secondary px-3.5 py-3"

/** The day's reward: the one signed today, else the one the next sign-in gives. */
export function todaysReward(overview: SigninOverview) {
  return overview.rewards[
    overview.info.isSign ? overview.info.totalSignDay - 1 : overview.info.totalSignDay
  ]
}

/** What the code's phase says under the picture. */
export function phaseLabel(phase: QrPhase) {
  switch (phase) {
    case "loading":
      return { tone: "idle" as Tone, label: a.loading }
    case "scanned":
      return { tone: "ok" as Tone, label: a.scanned }
    case "expired":
      return { tone: "bad" as Tone, label: a.expired }
    default:
      return { tone: "idle" as Tone, label: a.waiting }
  }
}

/**
 * The miHoYo BBS card: without an account a button that opens the sign-in
 * code and the way in by cookie; with one the account, its role, the daily
 * sign-in and the game's sign-in through it.
 */
export function AccountCard() {
  const account = useToolboxStore(s => s.auth?.account ?? null)
  const authError = useToolboxStore(s => s.authError)
  if (!account) return null
  return (
    <>
      <Member account={account} />
      {authError && <Notice tone="err" title={errorText(authError)} />}
    </>
  )
}

/**
 * The two ways in, as a short row beside the start button. Their dialogs
 * leave the launch card untouched until the player opens one.
 */
export function GuestSignInActions() {
  const account = useToolboxStore(s => s.auth?.account ?? null)
  const [cookie, setCookie] = useState(false)
  const [qr, setQr] = useState(false)
  if (account) return null
  return (
    <>
      <Button variant="outline" size="sm" className="btn-s gap-1.5" onPress={() => setQr(true)}>
        <QrIcon aria-hidden className="size-4" />
        {a.scanLogin}
      </Button>
      <Button variant="ghost" size="sm" className="btn-s" onPress={() => setCookie(true)}>
        {a.cookie}
      </Button>
      {qr && <QrDialog signedMid={null} onClose={() => setQr(false)} />}
      {cookie && <CookieDialog onClose={() => setCookie(false)} />}
    </>
  )
}

function Member({ account }: { account: Account }) {
  const overview = useToolboxStore(s => s.overview)
  const signinBusy = useToolboxStore(s => s.signinBusy)
  const signinError = useToolboxStore(s => s.signinError)
  const autoSignin = useToolboxStore(s => s.autoSignin)
  const useAccount = useToolboxStore(s => s.draft?.launch.useHoyolabAccount ?? false)
  const [rescan, setRescan] = useState(false)
  const role = account.roles.find(r => r.gameUid === account.selectedUid) ?? account.roles[0]
  const info = overview?.info ?? null
  const signTone: Tone = info ? (info.isSign ? "ok" : "warn") : "idle"
  const signLabel = signinBusy ? a.reading : info ? (info.isSign ? a.signed : a.canSign) : a.unknown
  const reward = overview ? todaysReward(overview) : undefined
  const signNow = async () => {
    await useToolboxStore.getState().checkSignin(true)
    const outcome = useToolboxStore.getState().overview?.outcome
    if (outcome === "signed") toast(a.signedToast, { variant: "success" })
    else if (outcome === "alreadySigned") toast(a.alreadyToast, { variant: "default" })
  }
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <CardHeader title={a.title}>
        <Button
          variant="ghost"
          size="sm"
          className="btn-s gap-1.5"
          onPress={() => void useToolboxStore.getState().logout()}
        >
          <LogOut aria-hidden className="size-3.5" />
          {a.logout}
        </Button>
        <Button variant="ghost" size="sm" className="btn-s gap-1.5" onPress={() => setRescan(true)}>
          <QrIcon aria-hidden className="size-3.5" />
          {a.switchAccount}
        </Button>
      </CardHeader>
      {rescan && <QrDialog signedMid={account.mid} onClose={() => setRescan(false)} />}
      <div className="grid min-w-0 items-start gap-3 lg:grid-cols-[300px_minmax(0,1fr)]">
        <div className="flex min-w-0 flex-col gap-2.5">
          <div className={`flex min-w-0 flex-col gap-2.5 ${PANE}`}>
            <div className="flex items-center gap-3">
              <Avatar name={account.nickname} />
              <div className="flex min-w-0 flex-col gap-0.5">
                <span className="truncate text-[14px]">{account.nickname}</span>
                <span className="text-[12px] text-muted">
                  {a.loggedAt(formatDateTime(account.loggedInAt))}
                </span>
              </div>
            </div>
            {role ? (
              <LabeledSelect
                label={a.role}
                size="s"
                className="w-full"
                value={role.gameUid}
                options={account.roles.map(r => ({
                  value: r.gameUid,
                  label: `${r.nickname} · ${r.regionName}`,
                  hint: a.level(r.level),
                }))}
                onChange={gameUid => void useToolboxStore.getState().selectRole(gameUid)}
              />
            ) : (
              <Notice tone="warn" title={a.noGenshinRole} />
            )}
          </div>
          <div className={`flex min-h-11 items-center gap-2 ${PANE}`}>
            <Switch
              checked={autoSignin}
              label={a.autoSignin}
              onChange={on => useToolboxStore.getState().setAutoSignin(on)}
            />
            <Tip content={a.autoSigninHint}>
              <span className="text-[13px]">{a.autoSignin}</span>
            </Tip>
          </div>
        </div>
        <div className="flex min-w-0 flex-col gap-2.5">
          <div className={`flex min-w-0 flex-col gap-2.5 ${PANE}`}>
            <div className="flex items-center justify-between gap-3">
              <span className="flex items-center gap-2 text-[13px] font-medium">
                <CalendarCheck aria-hidden className="size-4 text-muted" />
                {a.signin}
              </span>
              <StatusDot tone={signTone} halo>
                {signLabel}
              </StatusDot>
            </div>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[12px]">
              <span>
                <span className="text-muted">{a.totalDays}</span>
                <b className="tabular mx-1 text-[15px] font-semibold">
                  {info?.totalSignDay ?? "—"}
                </b>
                <span className="text-muted">{a.days}</span>
              </span>
              <span>
                <span className="text-muted">{a.missed}</span>
                <b className="tabular mx-1 text-[15px] font-semibold">
                  {info?.signCntMissed ?? "—"}
                </b>
                <span className="text-muted">{a.days}</span>
              </span>
              <Tip
                bubbleClassName="w-[280px]"
                content={
                  overview && overview.rewards.length > 0 ? (
                    <ol className="flex flex-col gap-1">
                      {overview.rewards
                        .map((reward, day) => ({ ...reward, day: day + 1 }))
                        .map(r => (
                          <li key={r.day} className="flex justify-between gap-3">
                            <span className="tabular text-muted">{r.day}</span>
                            <span>{a.reward(r.name, r.count)}</span>
                          </li>
                        ))}
                    </ol>
                  ) : undefined
                }
              >
                <span className="ml-auto tabular text-muted">
                  {reward ? a.reward(reward.name, reward.count) : a.noReward}
                </span>
              </Tip>
            </div>
            <div className="flex items-center gap-2">
              <Button
                variant="primary"
                size="sm"
                className="btn-s gap-1.5"
                isDisabled={signinBusy || info?.isSign === true || role === undefined}
                onPress={() => void signNow()}
              >
                {signinBusy ? (
                  <LoaderCircle
                    aria-hidden
                    className="size-4 animate-spin motion-reduce:animate-none"
                  />
                ) : (
                  <CalendarCheck aria-hidden className="size-4" />
                )}
                {signinBusy ? a.signing : a.signNow}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                className="btn-s ml-auto gap-1.5"
                isDisabled={signinBusy}
                onPress={() => void useToolboxStore.getState().checkSignin(false)}
              >
                <RefreshCw aria-hidden className="size-3.5" />
                {a.reload}
              </Button>
            </div>
            {signinError && <Notice tone="err" title={errorText(signinError)} />}
          </div>
          <div className={`flex min-h-11 items-center justify-between gap-3 ${PANE}`}>
            <div className="flex min-w-0 flex-col gap-0.5">
              <span className="text-[13px]">{a.autoLogin}</span>
              <span className="text-[12px] text-muted">{a.autoLoginHint}</span>
            </div>
            <Switch
              checked={useAccount}
              label={a.autoLogin}
              disabled={role === undefined}
              onChange={useHoyolabAccount =>
                useToolboxStore
                  .getState()
                  .change(d => ({ ...d, launch: { ...d.launch, useHoyolabAccount } }))
              }
            />
          </div>
        </div>
      </div>
    </div>
  )
}

function Avatar({ name }: { name: string }) {
  return (
    <span
      aria-hidden
      className="flex size-12 flex-none items-center justify-center rounded-full bg-(--accent-soft) font-semibold text-[20px] text-(--accent-text)"
    >
      {Array.from(name)[0] ?? ""}
    </span>
  )
}

/**
 * The sign-in code in a dialog, for a player without an account or for one
 * switching to another. It asks for a code at once and closes by itself once
 * an account other than `signedMid` is signed in.
 */
export function QrDialog({
  signedMid,
  onClose,
}: {
  signedMid: string | null
  onClose: () => void
}) {
  const qr = useToolboxStore(s => s.qr)
  const phase = useToolboxStore(s => s.qrPhase)
  const qrError = useToolboxStore(s => s.qrError)
  const mid = useToolboxStore(s => s.auth?.account?.mid ?? null)
  const state = phaseLabel(phase)
  useEffect(() => {
    void useToolboxStore.getState().startQr()
    // Closed any way, the code is dropped and asked about no more.
    return () => useToolboxStore.getState().stopQr()
  }, [])
  useEffect(() => {
    if (signedMid !== null && signedMid !== mid) {
      onClose()
    }
  }, [signedMid, mid, onClose])
  const close = () => {
    useToolboxStore.getState().stopQr()
    onClose()
  }
  return (
    <AlertDialog
      isOpen
      onOpenChange={open => {
        if (!open) close()
      }}
    >
      <AlertDialog.Backdrop isDismissable isKeyboardDismissDisabled={false}>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="w-[360px] max-w-full">
            <AlertDialog.Header>
              <AlertDialog.Heading>{a.title}</AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="flex flex-col items-center gap-3 text-[13px]">
              {qr ? (
                <QrCode value={qr.url} size={224} label={a.scanHint} />
              ) : (
                <div className="flex size-[224px] items-center justify-center rounded-[8px] bg-white">
                  <QrIcon aria-hidden className="size-16 text-black/20" />
                </div>
              )}
              <span>{a.scanHint}</span>
              <StatusDot tone={state.tone} halo>
                {state.label}
              </StatusDot>
              {qrError && <p className="text-(--err)">{errorText(qrError)}</p>}
            </AlertDialog.Body>
            <AlertDialog.Footer>
              <Button
                variant="outline"
                size="sm"
                className="btn-s"
                isDisabled={phase === "loading"}
                onPress={() => void useToolboxStore.getState().startQr()}
              >
                <RefreshCw aria-hidden className="size-3.5" />
                {a.refresh}
              </Button>
              <Button variant="tertiary" size="sm" className="btn-s" onPress={close}>
                {a.cancel}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  )
}
