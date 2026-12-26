// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { AlertDialog, Button, toast } from "@heroui/react"
import { CalendarCheck, LoaderCircle, LogOut, QrCode as QrIcon, RefreshCw } from "lucide-react"
import { useEffect, useState } from "react"
import { CardHeader } from "@/components/CardHeader"
import { LabeledSelect } from "@/components/LabeledSelect"
import { Notice } from "@/components/Notice"
import { Panel } from "@/components/Panel"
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
const INSET = "glass-inset rounded-[12px] bg-surface-secondary px-3 py-2"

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
 * The miHoYo BBS card: without an account a QR code for the BBS app and the
 * way in by cookie; with one the account, its role, the daily sign-in and
 * the game's sign-in through it.
 */
export function AccountCard() {
  const account = useToolboxStore(s => s.auth?.account ?? null)
  const authError = useToolboxStore(s => s.authError)
  return (
    <>
      {account ? <Member account={account} /> : <Guest />}
      {authError && <Notice tone="err" title={errorText(authError)} />}
    </>
  )
}

function Guest() {
  const qr = useToolboxStore(s => s.qr)
  const phase = useToolboxStore(s => s.qrPhase)
  const qrError = useToolboxStore(s => s.qrError)
  const [cookie, setCookie] = useState(false)
  const state = phaseLabel(phase)
  return (
    <Panel className="gap-3">
      <CardHeader title={a.loginTitle}>
        <Button variant="ghost" size="sm" className="btn-s" onPress={() => setCookie(true)}>
          {a.cookie}
        </Button>
      </CardHeader>
      <div className="flex flex-col items-center gap-3 py-2">
        {qr ? (
          <QrCode value={qr.url} size={176} label={a.scanHint} />
        ) : (
          <div className="flex size-44 items-center justify-center rounded-[8px] bg-white">
            <QrIcon aria-hidden className="size-16 text-black/20" />
          </div>
        )}
        <span className="text-[13px]">{a.scanHint}</span>
        <p className="text-center text-[12px] leading-5 text-muted">{a.scanDesc}</p>
        <StatusDot tone={state.tone} halo>
          {state.label}
        </StatusDot>
        <div className="flex gap-2">
          <Button
            variant="outline"
            size="sm"
            className="btn-s gap-1.5"
            isDisabled={phase === "loading"}
            onPress={() => void useToolboxStore.getState().startQr()}
          >
            <RefreshCw aria-hidden className="size-3.5" />
            {a.refresh}
          </Button>
          <Button variant="ghost" size="sm" className="btn-s" onPress={() => setCookie(true)}>
            {a.cookie}
          </Button>
        </div>
      </div>
      {qrError && <Notice tone="err" title={errorText(qrError)} />}
      {cookie && <CookieDialog onClose={() => setCookie(false)} />}
    </Panel>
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
    <Panel className="gap-3">
      <CardHeader title={a.title}>
        <Button
          variant="ghost"
          size="sm"
          className="btn-s gap-1.5"
          onPress={() => {
            setRescan(true)
            void useToolboxStore.getState().startQr()
          }}
        >
          <QrIcon aria-hidden className="size-3.5" />
          {a.rescan}
        </Button>
      </CardHeader>
      {rescan && <Rescan mid={account.mid} onClose={() => setRescan(false)} />}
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
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
          <span className="text-[12px] text-muted">{a.role}</span>
          <LabeledSelect
            label={a.role}
            size="s"
            className="w-60 max-w-full"
            value={role.gameUid}
            options={account.roles.map(r => ({
              value: r.gameUid,
              label: `${r.nickname} · ${r.regionName}`,
              hint: a.level(r.level),
            }))}
            onChange={gameUid => void useToolboxStore.getState().selectRole(gameUid)}
          />
        </div>
      ) : (
        <Notice tone="warn" title={a.noGenshinRole} />
      )}
      <span aria-hidden className="h-px bg-(--separator)" />
      <div className="flex items-center justify-between gap-3">
        <span className="flex items-center gap-2 text-[14px]">
          <CalendarCheck aria-hidden className="size-4 text-muted" />
          {a.signin}
        </span>
        <StatusDot tone={signTone} halo>
          {signLabel}
        </StatusDot>
      </div>
      <div className="grid grid-cols-2 gap-2">
        <Stat label={a.totalDays} value={info?.totalSignDay ?? null} />
        <Stat label={a.missed} value={info?.signCntMissed ?? null} />
      </div>
      <div className="flex items-center justify-between gap-3 text-[12px]">
        <span className="text-muted">{a.todayReward}</span>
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
          <span className="tabular">
            {reward ? a.reward(reward.name, reward.count) : a.noReward}
          </span>
        </Tip>
      </div>
      <Button
        variant="primary"
        isDisabled={signinBusy || info?.isSign === true || role === undefined}
        onPress={() => void signNow()}
      >
        {signinBusy ? (
          <LoaderCircle aria-hidden className="size-4 animate-spin motion-reduce:animate-none" />
        ) : (
          <CalendarCheck aria-hidden className="size-4" />
        )}
        {signinBusy ? a.signing : a.signNow}
      </Button>
      {signinError && <Notice tone="err" title={errorText(signinError)} />}
      <div className="flex items-center justify-between gap-3">
        <span className="flex items-center gap-2 text-[13px]">
          <Switch
            checked={autoSignin}
            label={a.autoSignin}
            onChange={on => useToolboxStore.getState().setAutoSignin(on)}
          />
          <Tip content={a.autoSigninHint}>
            <span>{a.autoSignin}</span>
          </Tip>
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="btn-s gap-1.5"
          isDisabled={signinBusy}
          onPress={() => void useToolboxStore.getState().checkSignin(false)}
        >
          <RefreshCw aria-hidden className="size-3.5" />
          {a.reload}
        </Button>
      </div>
      <span aria-hidden className="h-px bg-(--separator)" />
      <div className="flex items-center justify-between gap-3">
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
      <Button
        variant="ghost"
        size="sm"
        className="btn-s gap-1.5 self-start text-muted"
        onPress={() => void useToolboxStore.getState().logout()}
      >
        <LogOut aria-hidden className="size-3.5" />
        {a.logout}
      </Button>
    </Panel>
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

function Stat({ label, value }: { label: string; value: number | null }) {
  return (
    <div className={`flex flex-col gap-0.5 ${INSET}`}>
      <span className="text-[12px] text-muted">{label}</span>
      <span className="tabular text-[20px] leading-tight font-semibold">
        {value ?? "—"}
        {value !== null && (
          <span className="ml-1 text-[12px] font-normal text-muted">{a.days}</span>
        )}
      </span>
    </div>
  )
}

/**
 * Scanning for another account while one is signed in: the code in a
 * dialog. It closes by itself once another account is confirmed.
 */
function Rescan({ mid, onClose }: { mid: string; onClose: () => void }) {
  const qr = useToolboxStore(s => s.qr)
  const phase = useToolboxStore(s => s.qrPhase)
  const qrError = useToolboxStore(s => s.qrError)
  const signedMid = useToolboxStore(s => s.auth?.account?.mid ?? null)
  const state = phaseLabel(phase)
  useEffect(() => {
    if (signedMid !== null && signedMid !== mid) {
      useToolboxStore.getState().stopQr()
      onClose()
    }
  }, [signedMid, mid, onClose])
  return (
    <AlertDialog
      isOpen
      onOpenChange={open => {
        if (!open) onClose()
      }}
    >
      <AlertDialog.Backdrop isDismissable isKeyboardDismissDisabled={false}>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="w-[360px] max-w-full">
            <AlertDialog.Header>
              <AlertDialog.Heading>{a.loginTitle}</AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="flex flex-col items-center gap-3 text-[13px]">
              {qr && <QrCode value={qr.url} size={200} label={a.scanHint} />}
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
                {a.refresh}
              </Button>
              <Button
                variant="tertiary"
                size="sm"
                className="btn-s"
                onPress={() => {
                  useToolboxStore.getState().stopQr()
                  onClose()
                }}
              >
                {a.cancel}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  )
}
