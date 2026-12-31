// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { AlertDialog, Button } from "@heroui/react"
import { Pencil } from "lucide-react"
import { useState } from "react"
import { Segmented } from "@/components/Segmented"
import { text } from "@/i18n"
import type { BoolKey } from "@/lib/backend/toolbox"
import { NumberInput, SettingList, Toggle } from "./fields"
import { Cell, Group, ToggleGrid } from "./groups"
import { HotkeyInput } from "./HotkeyInput"
import { type Editor, Rows, ToggleSwitch } from "./SettingsCard"

const t = text.toolbox
const s = t.settings

/** The switches of a feature, as `(label, setting)` pairs in the panel's order. */
type Switch = readonly [label: string, key: BoolKey]

const ISLAND_SWITCHES: readonly Switch[] = [
  [s.switches.disableFog, "disableFog"],
  [s.switches.hideGrass, "hideGrass"],
  [s.switches.hideQuestBanner, "hideQuestBanner"],
  [s.switches.disableEventCameraMove, "disableEventCameraMove"],
  [s.switches.disableShowDamageText, "disableShowDamageText"],
  [s.switches.removeOpenTeamProgress, "removeOpenTeamProgress"],
  [s.switches.clockSpeedUp, "enableInLevelClockPageSpeedUp"],
  [s.switches.perspective, "disablePlayerPerspective"],
  [s.switches.diveMosaic, "disablePlayerDiveMosaic"],
  [s.switches.gamepad, "gamepadHotSwitchEnabled"],
  [s.switches.combineEntry, "redirectCombineEntry"],
  [s.switches.weakMap, "weakMapCheck"],
  [s.switches.paimon, "displayPaimon"],
  [s.switches.debug, "debugMode"],
  [s.switches.hidePlayerInfo, "hidePlayerInfo"],
  [s.switches.fastSkip, "fastSkipTalk"],
  [s.switches.catherine, "redirectCatherine"],
  [s.switches.legacyMenu, "legacyPaimonMenu"],
]

const RESIN: readonly Switch[] = [
  [s.resin.original, "resinOriginal"],
  [s.resin.primogem, "resinPrimogem"],
  [s.resin.fragile, "resinFragile"],
  [s.resin.transient, "resinTransient"],
  [s.resin.condensed, "resinCondensed"],
]

const STARS: readonly Switch[] = [
  [s.stars.one, "autopickupStar1"],
  [s.stars.two, "autopickupStar2"],
  [s.stars.three, "autopickupStar3"],
  [s.stars.four, "autopickupStar4"],
]

const KINDS: readonly Switch[] = [
  [s.artifact, "autopickupArtifact"],
  [s.collectible, "autopickupCollectible"],
]

const BLACKLISTS = ["autopickupBlacklist1", "autopickupBlacklist2", "autopickupBlacklist3"] as const
/** The Autopickup plugin's presets, numbered as its config names them. */
const PRESETS = [1, 2, 3] as const
const SEPARATORS = /[\t\r\n ,;|]+/

/** The names the plugin reads from one blacklist string, split as the plugin splits them. */
export function blacklistItems(text: string): string[] {
  return [...new Set(text.split(SEPARATORS).filter(Boolean))]
}

const CD_SWITCHES: readonly Switch[] = [
  [s.cdSkill, "skillCdSkill"],
  [s.cdBurst, "skillCdBurst"],
  [s.cdCharge, "skillCdCharge"],
  [s.cdEnergy, "skillCdEnergy"],
]

/** A switch with a number beside it, enabled by the switch; the number stays visible but greyed out. */
function ValueCell({
  title,
  enabled,
  onToggle,
  value,
  label,
  min,
  max,
  unit,
  onCommit,
}: {
  title: string
  enabled: boolean
  onToggle: (on: boolean) => void
  value: number
  label: string
  min: number
  max: number
  unit?: string
  onCommit: (value: number) => void
}) {
  return (
    <Cell title={title}>
      <ToggleSwitch title={title} checked={enabled} onChange={onToggle} />
      <NumberInput
        value={value}
        label={label}
        min={min}
        max={max}
        unit={unit}
        disabled={!enabled}
        onCommit={onCommit}
      />
    </Cell>
  )
}

/** The Island DLL's enhancements: the picture, the frame rate and what else the player sees. */
export function IslandTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  const switches = (list: readonly Switch[]) =>
    list.map(([title, key]) => ({
      title,
      checked: settings[key],
      onChange: (on: boolean) => patch(key, on),
    }))
  return (
    <Rows>
      <SettingList>
        <Toggle
          title={s.island}
          hint={s.islandHint}
          checked={settings.islandEnabled}
          onChange={islandEnabled => set({ islandEnabled })}
        />
      </SettingList>
      <Group title={s.groups.islandPicture} className="grid-cols-2 lg:grid-cols-4">
        <ValueCell
          title={s.fov}
          enabled={settings.fovEnabled}
          onToggle={fovEnabled => set({ fovEnabled })}
          value={settings.targetFov}
          label={s.fovValue}
          min={1}
          max={179}
          unit="°"
          onCommit={targetFov => set({ targetFov })}
        />
        <ValueCell
          title={s.fps}
          enabled={settings.fpsEnabled}
          onToggle={fpsEnabled => set({ fpsEnabled })}
          value={settings.targetFps}
          label={s.fpsValue}
          min={1}
          max={2000}
          unit="fps"
          onCommit={targetFps => set({ targetFps })}
        />
        <ValueCell
          title={s.backgroundFps}
          enabled={settings.backgroundFpsEnabled}
          onToggle={backgroundFpsEnabled => set({ backgroundFpsEnabled })}
          value={settings.backgroundFps}
          label={s.backgroundFpsValue}
          min={1}
          max={2000}
          unit="fps"
          onCommit={backgroundFps => set({ backgroundFps })}
        />
        <Cell title={s.switches.hotkey} hint={s.hotkeyUi.hint}>
          <HotkeyInput
            value={settings.combineMenuHotkey}
            label={s.switches.hotkey}
            unsetLabel={s.hotkeyUi.unset}
            recordingLabel={s.hotkeyUi.recording}
            clearLabel={s.hotkeyUi.clear}
            onChange={combineMenuHotkey => set({ combineMenuHotkey })}
          />
        </Cell>
      </Group>
      <Group title={s.groups.islandSwitches}>
        <ToggleGrid items={switches(ISLAND_SWITCHES)} />
      </Group>
      <Group title={s.groups.islandResin}>
        <ToggleGrid items={switches(RESIN)} />
      </Group>
    </Rows>
  )
}

type SwitchEditor = Pick<Editor, "patch"> & { settings: Editor["draft"]["launch"] }

/** A few switches side by side, each with its label before it. */
function InlineSwitches({ list, settings, patch }: { list: readonly Switch[] } & SwitchEditor) {
  return (
    <>
      {list.map(([title, key]) => (
        <span key={key} className="flex items-center gap-2 text-[13px]">
          {title}
          <ToggleSwitch
            title={title}
            checked={settings[key]}
            onChange={value => patch(key, value)}
          />
        </span>
      ))}
    </>
  )
}

/** The Autopickup plugin: what it picks up, by stars and kind, and what it leaves. */
export function AutopickupTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  const [editing, setEditing] = useState(false)
  const preset = PRESETS.find(n => n === settings.autopickupPreset) ?? 1
  const blacklistKey = BLACKLISTS[preset - 1] ?? BLACKLISTS[0]
  const blacklist = settings[blacklistKey]
  const items = blacklistItems(blacklist)
  return (
    <Rows>
      <SettingList>
        <Toggle
          title={s.autopickup}
          hint={s.autopickupHint}
          checked={settings.autopickupEnabled}
          onChange={autopickupEnabled => set({ autopickupEnabled })}
        />
      </SettingList>
      <Group title={s.groups.pickup} className="grid-cols-1 sm:grid-cols-2 lg:grid-cols-3">
        <Cell title={s.autopickupStars} className="sm:col-span-2">
          <InlineSwitches list={STARS} settings={settings} patch={patch} />
        </Cell>
        <Cell title={s.pickupKinds}>
          <InlineSwitches list={KINDS} settings={settings} patch={patch} />
        </Cell>
      </Group>
      <Group title={s.groups.pickupRules} className="grid-cols-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <span className="text-[12px] text-muted">{s.blacklistUi.currentPreset}</span>
          <Segmented
            label={s.preset}
            size="s"
            value={String(preset)}
            options={PRESETS.map(n => ({ value: String(n), label: s.presets[n] }))}
            onPick={preset => set({ autopickupPreset: Number(preset) })}
          />
          <Button
            variant="outline"
            size="sm"
            className="btn-s ml-auto gap-1.5"
            onPress={() => setEditing(true)}
          >
            <Pencil aria-hidden className="size-3.5" />
            {s.blacklistUi.set}
          </Button>
        </div>
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-[12px] text-muted">
              {s.blacklistUi.presetMaterials(s.presets[preset])}
              <span className="ml-2 text-[11px] opacity-75">
                {s.blacklistUi.count(items.length)}
              </span>
            </span>
            <span className="text-[11px] text-muted opacity-75">{s.blacklistUi.skipped}</span>
          </div>
          {items.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              {items.map(item => (
                <span
                  key={item}
                  className="inline-flex h-8 max-w-full items-center gap-1.5 rounded-[9px] border border-[color-mix(in_srgb,var(--accent)_30%,transparent)] bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] px-3 text-[12px] text-foreground"
                >
                  <span aria-hidden className="size-1.5 flex-none rounded-full bg-(--accent)" />
                  <span className="break-all">{item}</span>
                </span>
              ))}
            </div>
          ) : (
            <span className="text-[12px] text-muted opacity-80">{s.blacklistUi.empty}</span>
          )}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-(--separator) pt-2 text-[11px] text-muted">
          <span>{s.blacklistUi.switchHint}</span>
          <span className="text-(--ok)">✓ {s.blacklistUi.liveHint}</span>
        </div>
      </Group>
      {editing && (
        <BlacklistDialog
          preset={preset}
          initial={blacklist}
          onSave={text => patch(blacklistKey, text.trim())}
          onClose={() => setEditing(false)}
        />
      )}
    </Rows>
  )
}

function BlacklistDialog({
  preset,
  initial,
  onSave,
  onClose,
}: {
  preset: 1 | 2 | 3
  initial: string
  onSave: (text: string) => void
  onClose: () => void
}) {
  const [text, setText] = useState(initial)
  const count = blacklistItems(text).length
  return (
    <AlertDialog
      isOpen
      onOpenChange={open => {
        if (!open) onClose()
      }}
    >
      <AlertDialog.Backdrop isDismissable isKeyboardDismissDisabled={false}>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="w-[560px] max-w-full">
            <AlertDialog.Header>
              <AlertDialog.Heading className="flex items-center gap-2">
                {s.blacklistUi.dialogTitle}
                <span className="rounded-[5px] border border-[color-mix(in_srgb,var(--accent)_35%,transparent)] bg-[color-mix(in_srgb,var(--accent)_20%,transparent)] px-1.5 py-0.5 text-[10px] font-normal text-(--accent-text)">
                  {s.presets[preset]}
                </span>
              </AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="flex flex-col gap-2 text-[13px]">
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12px] text-foreground">{s.blacklistUi.field}</span>
                <span className="text-[11px] text-muted">{s.blacklistUi.filled(count)}</span>
              </div>
              <div className="rounded-[9px] border border-[color-mix(in_srgb,var(--accent)_24%,transparent)] bg-[color-mix(in_srgb,var(--accent)_12%,transparent)] px-3 py-2 text-[11px] leading-5 text-muted">
                <b className="font-medium text-(--accent-text)">{s.blacklistUi.separatorTitle}</b>
                {s.blacklistUi.separatorHint}
              </div>
              <textarea
                autoFocus
                value={text}
                onChange={e => setText(e.currentTarget.value)}
                aria-label={s.blacklistUi.field}
                placeholder={s.blacklistUi.placeholder}
                rows={7}
                spellCheck={false}
                className="mg-field min-h-[150px] resize-y rounded-[11px] border bg-(--field-background) px-3 py-2.5 text-[13px] leading-6 text-foreground outline-none"
              />
              <p className="text-[11px] leading-5 text-muted">
                <span className="mr-1 text-(--ok)">✓</span>
                {s.blacklistUi.underHint}
              </p>
              <div className="flex items-center justify-between gap-3 text-[11px] text-muted opacity-80">
                <span>{s.blacklistUi.example}</span>
                <span>{s.blacklistUi.onlyCurrent}</span>
              </div>
            </AlertDialog.Body>
            <AlertDialog.Footer>
              <Button variant="tertiary" onPress={onClose}>
                {s.blacklistUi.cancel}
              </Button>
              <Button
                variant="primary"
                onPress={() => {
                  onSave(text)
                  onClose()
                }}
              >
                {s.blacklistUi.save}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  )
}

/** The DisplayCD plugin: which cooldowns show. */
export function SkillCdTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  return (
    <Rows>
      <SettingList>
        <Toggle
          title={s.cd}
          hint={s.cdHint}
          checked={settings.skillCdEnabled}
          onChange={skillCdEnabled => set({ skillCdEnabled })}
        />
        <Toggle
          title={s.cdAlways}
          className="min-h-10 py-2"
          checked={settings.skillCdAlwaysIcon}
          onChange={skillCdAlwaysIcon => set({ skillCdAlwaysIcon })}
        />
      </SettingList>
      <Group title={s.groups.cd}>
        <ToggleGrid
          className="grid-cols-2 lg:grid-cols-4"
          items={CD_SWITCHES.map(([title, key]) => ({
            title,
            checked: settings[key],
            onChange: (on: boolean) => patch(key, on),
          }))}
        />
      </Group>
    </Rows>
  )
}
