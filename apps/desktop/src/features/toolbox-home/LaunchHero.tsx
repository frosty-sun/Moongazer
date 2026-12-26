// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { Button } from "@heroui/react"
import iconUrl from "@logo/icon.svg?url"
import { LoaderCircle, Play, Square } from "lucide-react"
import { Notice } from "@/components/Notice"
import { Panel } from "@/components/Panel"
import { StatusDot, type Tone } from "@/components/StatusDot"
import { Tag } from "@/components/Tag"
import { text } from "@/i18n"
import type { LaunchSettings } from "@/lib/backend/toolbox"
import { useElevationStore } from "@/stores/elevationStore"
import { useToolboxStore } from "@/stores/toolboxStore"
import { errorText, needsContent, needsElevation } from "./errors"

const t = text.toolbox

/** What the start loads into the game, by its setting. */
export function enhancements(settings: LaunchSettings) {
  return [settings.islandEnabled, settings.autopickupEnabled, settings.skillCdEnabled]
}

export function displayMode(settings: LaunchSettings) {
  return settings.exclusive ? "exclusive" : settings.borderless ? "borderless" : "fullscreen"
}

/** The settings with one display mode on and the others off. */
export function withDisplayMode(mode: string): Partial<LaunchSettings> {
  return {
    fullscreen: mode === "fullscreen",
    borderless: mode === "borderless",
    exclusive: mode === "exclusive",
  }
}

/** The content the enabled enhancements need and the content folder lacks. */
export function missingContent(
  enabled: boolean[],
  content: {
    fulltrust: boolean
    islandVersions: string[]
    autopickup: boolean
    displayCd: boolean
  } | null,
  game: { installedVersion: string | null } | null,
) {
  if (!content) return []
  const missing: string[] = []
  if (enabled.some(Boolean) && !content.fulltrust) missing.push(t.content.fulltrust)
  if (enabled[0] && content.islandVersions.length === 0) missing.push(t.content.island)
  if (enabled[0] && game?.installedVersion === null) missing.push(t.content.island)
  if (enabled[1] && !content.autopickup) missing.push(t.content.autopickup)
  if (enabled[2] && !content.displayCd) missing.push(t.content.cd)
  return missing
}

/**
 * The card at the top: the game, where it is and whether it runs, the start
 * and end buttons, and what the start will load; under it, what is wrong.
 */
export function LaunchHero() {
  const view = useToolboxStore(s => s.view)
  const draft = useToolboxStore(s => s.draft)
  const status = useToolboxStore(s => s.status)
  const launching = useToolboxStore(s => s.launching)
  const stopping = useToolboxStore(s => s.stopping)
  const launchError = useToolboxStore(s => s.launchError)
  const stopError = useToolboxStore(s => s.stopError)
  const findError = useToolboxStore(s => s.findError)
  const finding = useToolboxStore(s => s.finding)
  const content = useToolboxStore(s => s.content)
  const loadError = useToolboxStore(s => s.loadError)
  const statusError = useToolboxStore(s => s.statusError)
  const elevationAvailable = useElevationStore(s => s.status?.available ?? true)
  const game = view?.game ?? null
  const settings = draft?.launch ?? null
  const running = status?.running === true
  const loading = !view || !settings || !status

  const state = loading
    ? { tone: "idle" as Tone, label: t.status.unknown }
    : launching || status.launching
      ? { tone: "warn" as Tone, label: t.status.starting }
      : running
        ? { tone: "ok" as Tone, label: t.status.running }
        : { tone: "idle" as Tone, label: t.status.stopped }
  const scheme = settings
    ? settings.scheme
      ? (view?.schemes.find(s => s.id === settings.scheme)?.label ?? settings.scheme)
      : null
    : null
  const region = game ? t.region[game.isOversea ? "os" : "cn"] : null
  const version = game
    ? game.installedVersion === null
      ? t.updating
      : t.version(game.installedVersion ?? game.configVersion ?? "")
    : null
  const count = settings ? enhancements(settings).filter(Boolean).length : 0
  const missing = settings ? missingContent(enhancements(settings), content, game) : []

  return (
    <Panel className="gap-4">
      <div className="flex flex-wrap items-center gap-4">
        <img
          src={iconUrl}
          alt=""
          width={56}
          height={56}
          className="pointer-events-none size-14 flex-none rounded-[16px]"
        />
        <div className="flex min-w-0 flex-[1_1_240px] flex-col gap-1">
          <StatusDot tone={state.tone} halo>
            {state.label}
          </StatusDot>
          <h2 className="font-semibold text-[24px] leading-[1.3] tracking-[0.04em]">{t.game}</h2>
          <div className="flex flex-wrap gap-x-2 text-[12px] text-muted">
            {[scheme ?? region, version, game ? t.path : t.pathUnset]
              .filter(Boolean)
              .map((line, i) => (
                <span key={line} className="flex gap-x-2">
                  {i > 0 && <span aria-hidden>·</span>}
                  {line}
                </span>
              ))}
          </div>
        </div>
        <div className="flex flex-col items-end gap-2">
          <LaunchButton
            running={running}
            loading={loading}
            launching={launching}
            here={status?.launchedHere ?? false}
            stopping={stopping}
          />
          <span className="text-[12px] text-muted">{count > 0 ? t.apply(count) : t.applyNone}</span>
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {settings && (
          <>
            <Tag tone={settings.islandEnabled ? "ok" : "default"} outline={!settings.islandEnabled}>
              {t.enhancements.island}
            </Tag>
            <Tag
              tone={settings.autopickupEnabled ? "ok" : "default"}
              outline={!settings.autopickupEnabled}
            >
              {t.enhancements.autopickup}
            </Tag>
            <Tag
              tone={settings.skillCdEnabled ? "ok" : "default"}
              outline={!settings.skillCdEnabled}
            >
              {t.enhancements.cd}
            </Tag>
          </>
        )}
        <span className="ml-auto flex gap-2">
          <Button
            variant="ghost"
            size="sm"
            className="btn-s"
            isDisabled={finding !== null}
            onPress={() => void useToolboxStore.getState().locate()}
          >
            {finding === "locate" ? t.locating : t.locate}
          </Button>
          <Button
            variant="outline"
            size="sm"
            className="btn-s"
            isDisabled={finding !== null}
            onPress={() => void useToolboxStore.getState().choose()}
          >
            {finding === "choose" ? t.locating : t.changePath}
          </Button>
        </span>
      </div>
      <PathLine path={draft?.gamePath ?? ""} error={view?.gameError ?? null} />
      {missing.length > 0 && !launchError && (
        <Notice
          tone="warn"
          title={t.content.title}
          detail={missing.map(t.missing).join(" · ")}
          actions={<ImportButton />}
        />
      )}
      {settings && enhancements(settings).some(Boolean) && status && !status.elevated && (
        <Notice
          tone="warn"
          title={t.needsElevation}
          actions={
            elevationAvailable ? (
              <RestartElevated />
            ) : (
              <span className="text-[12px] text-muted">{t.elevationUnavailable}</span>
            )
          }
        />
      )}
      {launchError && (
        <Notice
          tone="err"
          title={errorText(launchError)}
          actions={
            needsElevation(launchError) ? (
              <RestartElevated />
            ) : needsContent(launchError) ? (
              <ImportButton />
            ) : undefined
          }
        />
      )}
      {stopError && <Notice tone="err" title={t.stopFailed} detail={errorText(stopError)} />}
      {findError && (
        <Notice
          tone={findError.kind === "notFound" ? "warn" : "err"}
          title={findError.kind === "notFound" ? t.notFound : errorText(findError)}
        />
      )}
      {loadError && <Notice tone="err" title={errorText(loadError)} />}
      {statusError && <Notice tone="err" title={t.status.readFailed} />}
    </Panel>
  )
}

function LaunchButton({
  running,
  loading,
  launching,
  here,
  stopping,
}: {
  running: boolean
  loading: boolean
  launching: boolean
  here: boolean
  stopping: boolean
}) {
  const store = useToolboxStore.getState
  if (loading) return <Button isDisabled variant="tertiary" className="w-32" />
  if (running)
    return here ? (
      <Button
        variant="danger-soft"
        isDisabled={stopping}
        onPress={() => void store().stop()}
        className="gap-2"
      >
        <Square aria-hidden className="size-3.5 fill-current" />
        {stopping ? t.stopping : t.stop}
      </Button>
    ) : (
      <Button isDisabled variant="tertiary" className="gap-2">
        <Square aria-hidden className="size-3.5" />
        {t.status.running}
      </Button>
    )
  return (
    <Button
      variant="primary"
      isDisabled={loading || launching}
      onPress={() => void store().launch()}
      className="gap-2"
    >
      {launching ? (
        <LoaderCircle aria-hidden className="size-4 animate-spin motion-reduce:animate-none" />
      ) : (
        <Play aria-hidden className="size-4 fill-current" />
      )}
      {launching ? t.launching : t.launch}
    </Button>
  )
}

function RestartElevated() {
  const busy = useElevationStore(s => s.busy)
  const error = useElevationStore(s => s.error)
  return (
    <>
      <Button
        variant="outline"
        size="sm"
        className="btn-s"
        isDisabled={busy}
        onPress={() => void useElevationStore.getState().restart()}
      >
        {t.restartElevated}
      </Button>
      {error && <span className="text-[12px] text-(--err)">{error.message}</span>}
    </>
  )
}

export function ImportButton() {
  const importing = useToolboxStore(s => s.importing)
  return (
    <Button
      variant="outline"
      size="sm"
      className="btn-s"
      isDisabled={importing}
      onPress={() => void useToolboxStore.getState().importContent()}
    >
      {importing ? t.content.importing : t.content.import}
    </Button>
  )
}

function PathLine({ path, error }: { path: string; error: string | null }) {
  return (
    <div className="glass-inset flex min-h-9 flex-wrap items-center gap-x-3 gap-y-1 rounded-[12px] bg-surface-secondary px-3 py-2 text-[12px]">
      {path ? (
        <>
          <span className="flex-none text-muted">{t.path}</span>
          <span className="select-text min-w-0 break-all font-mono">{path}</span>
        </>
      ) : (
        <span className="text-muted">{t.pathUnset}</span>
      )}
      {error && <span className="select-text text-(--err)">{t.pathInvalid}</span>}
    </div>
  )
}
