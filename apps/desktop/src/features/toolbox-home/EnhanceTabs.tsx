// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { Segmented } from "@/components/Segmented"
import { text } from "@/i18n"
import type { BoolKey } from "@/lib/backend/toolbox"
import { NumberInput, SettingList, TextInput, Toggle } from "./fields"
import { Cell, Group, ToggleGrid } from "./groups"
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
        <Cell title={s.switches.hotkey}>
          <NumberInput
            value={settings.combineMenuHotkey}
            label={s.switches.hotkey}
            min={0}
            max={255}
            onCommit={combineMenuHotkey => set({ combineMenuHotkey })}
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
      <Group title={s.groups.pickupRules} className="grid-cols-1 sm:grid-cols-2 lg:grid-cols-3">
        <Cell title={s.preset}>
          <Segmented
            label={s.preset}
            size="s"
            value={String(settings.autopickupPreset)}
            options={PRESETS.map(n => ({ value: String(n), label: s.presets[n] }))}
            onPick={preset => set({ autopickupPreset: Number(preset) })}
          />
        </Cell>
        <Cell title={s.blacklist} hint={s.blacklistHint} className="sm:col-span-2">
          <div className="flex w-full flex-col gap-2">
            {BLACKLISTS.map((key, i) => (
              <TextInput
                key={key}
                value={settings[key]}
                label={s.blacklistN(i + 1)}
                placeholder={s.blacklist}
                className="w-full"
                onCommit={value => patch(key, value)}
              />
            ))}
          </div>
        </Cell>
      </Group>
    </Rows>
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
