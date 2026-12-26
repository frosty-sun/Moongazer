// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { Segmented } from "@/components/Segmented"
import { text } from "@/i18n"
import type { BoolKey } from "@/lib/backend/toolbox"
import { NumberInput, Setting, SettingList, TextInput, Toggle } from "./fields"
import { Columns, type Editor, ToggleSwitch } from "./SettingsCard"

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

const BLACKLISTS = ["autopickupBlacklist1", "autopickupBlacklist2", "autopickupBlacklist3"] as const
/** The Autopickup plugin's presets, numbered as its config names them. */
const PRESETS = [1, 2, 3] as const

const CD_SWITCHES: readonly Switch[] = [
  [s.cdSkill, "skillCdSkill"],
  [s.cdBurst, "skillCdBurst"],
  [s.cdCharge, "skillCdCharge"],
  [s.cdEnergy, "skillCdEnergy"],
]

/** A switch in a row with nothing else; the rows of a list share a tighter height. */
function SwitchRow({
  title,
  checked,
  onChange,
}: {
  title: string
  checked: boolean
  onChange: (on: boolean) => void
}) {
  return (
    <Setting title={title} className="min-h-10 py-2">
      <ToggleSwitch title={title} checked={checked} onChange={onChange} />
    </Setting>
  )
}

/** The Island DLL's enhancements: the picture, the frame rate and what else the player sees. */
export function IslandTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  return (
    <>
      <SettingList>
        <Toggle
          title={s.island}
          hint={s.islandHint}
          checked={settings.islandEnabled}
          onChange={islandEnabled => set({ islandEnabled })}
        />
      </SettingList>
      <Columns>
        <SettingList>
          <Setting title={s.fov}>
            {settings.fovEnabled && (
              <NumberInput
                value={settings.targetFov}
                label={s.fovValue}
                min={1}
                max={179}
                unit="°"
                onCommit={targetFov => set({ targetFov })}
              />
            )}
            <ToggleSwitch
              title={s.fov}
              checked={settings.fovEnabled}
              onChange={fovEnabled => set({ fovEnabled })}
            />
          </Setting>
          <Setting title={s.fps}>
            {settings.fpsEnabled && (
              <NumberInput
                value={settings.targetFps}
                label={s.fpsValue}
                min={1}
                max={2000}
                unit="fps"
                onCommit={targetFps => set({ targetFps })}
              />
            )}
            <ToggleSwitch
              title={s.fps}
              checked={settings.fpsEnabled}
              onChange={fpsEnabled => set({ fpsEnabled })}
            />
          </Setting>
          <Setting title={s.backgroundFps}>
            {settings.backgroundFpsEnabled && (
              <NumberInput
                value={settings.backgroundFps}
                label={s.backgroundFpsValue}
                min={1}
                max={2000}
                unit="fps"
                onCommit={backgroundFps => set({ backgroundFps })}
              />
            )}
            <ToggleSwitch
              title={s.backgroundFps}
              checked={settings.backgroundFpsEnabled}
              onChange={backgroundFpsEnabled => set({ backgroundFpsEnabled })}
            />
          </Setting>
          <Setting title={s.switches.hotkey}>
            <NumberInput
              value={settings.combineMenuHotkey}
              label={s.switches.hotkey}
              min={0}
              max={255}
              onCommit={combineMenuHotkey => set({ combineMenuHotkey })}
            />
          </Setting>
          <Setting title={s.switches.resin}>
            <span className="flex flex-wrap justify-end gap-x-4 gap-y-2">
              {RESIN.map(([label, key]) => (
                <span key={key} className="flex items-center gap-2 text-[12px]">
                  {label}
                  <ToggleSwitch
                    title={label}
                    checked={settings[key]}
                    onChange={value => patch(key, value)}
                  />
                </span>
              ))}
            </span>
          </Setting>
        </SettingList>
        <SettingList>
          {ISLAND_SWITCHES.map(([label, key]) => (
            <SwitchRow
              key={key}
              title={label}
              checked={settings[key]}
              onChange={value => patch(key, value)}
            />
          ))}
        </SettingList>
      </Columns>
    </>
  )
}

/** The Autopickup plugin: what it picks up, by stars and kind, and what it leaves. */
export function AutopickupTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  return (
    <>
      <SettingList>
        <Toggle
          title={s.autopickup}
          hint={s.autopickupHint}
          checked={settings.autopickupEnabled}
          onChange={autopickupEnabled => set({ autopickupEnabled })}
        />
      </SettingList>
      <Columns>
        <SettingList>
          <Setting title={s.autopickupStars}>
            <span className="flex gap-3">
              {STARS.map(([label, key]) => (
                <span key={key} className="flex items-center gap-2 text-[12px]">
                  {label}
                  <ToggleSwitch
                    title={label}
                    checked={settings[key]}
                    onChange={value => patch(key, value)}
                  />
                </span>
              ))}
            </span>
          </Setting>
          <SwitchRow
            title={s.artifact}
            checked={settings.autopickupArtifact}
            onChange={autopickupArtifact => set({ autopickupArtifact })}
          />
          <SwitchRow
            title={s.collectible}
            checked={settings.autopickupCollectible}
            onChange={autopickupCollectible => set({ autopickupCollectible })}
          />
        </SettingList>
        <SettingList>
          <Setting title={s.preset}>
            <Segmented
              label={s.preset}
              size="s"
              value={String(settings.autopickupPreset)}
              options={PRESETS.map(n => ({ value: String(n), label: s.presets[n] }))}
              onPick={preset => set({ autopickupPreset: Number(preset) })}
            />
          </Setting>
          {BLACKLISTS.map((key, i) => (
            <Setting
              key={key}
              title={s.blacklistN(i + 1)}
              hint={i === 0 ? s.blacklistHint : undefined}
            >
              <TextInput
                value={settings[key]}
                label={s.blacklistN(i + 1)}
                placeholder={s.blacklist}
                onCommit={value => patch(key, value)}
              />
            </Setting>
          ))}
        </SettingList>
      </Columns>
    </>
  )
}

/** The DisplayCD plugin: which cooldowns show. */
export function SkillCdTab({ draft, set, patch }: Editor) {
  const settings = draft.launch
  return (
    <>
      <SettingList>
        <Toggle
          title={s.cd}
          hint={s.cdHint}
          checked={settings.skillCdEnabled}
          onChange={skillCdEnabled => set({ skillCdEnabled })}
        />
      </SettingList>
      <Columns>
        <SettingList>
          {CD_SWITCHES.map(([label, key]) => (
            <SwitchRow
              key={key}
              title={label}
              checked={settings[key]}
              onChange={value => patch(key, value)}
            />
          ))}
        </SettingList>
        <SettingList>
          <SwitchRow
            title={s.cdAlways}
            checked={settings.skillCdAlwaysIcon}
            onChange={skillCdAlwaysIcon => set({ skillCdAlwaysIcon })}
          />
        </SettingList>
      </Columns>
    </>
  )
}
