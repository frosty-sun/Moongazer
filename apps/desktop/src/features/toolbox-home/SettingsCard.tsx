// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { Button } from "@heroui/react"
import { Plus, X } from "lucide-react"
import { type ReactNode, useState } from "react"
import { CardHeader } from "@/components/CardHeader"
import { LabeledSelect } from "@/components/LabeledSelect"
import { Notice } from "@/components/Notice"
import { Panel } from "@/components/Panel"
import { Segmented } from "@/components/Segmented"
import { StatusDot } from "@/components/StatusDot"
import { Switch } from "@/components/Switch"
import { TabFrame } from "@/components/TabFrame"
import { Tag } from "@/components/Tag"
import { Tip } from "@/components/Tip"
import { text } from "@/i18n"
import type { DelayedProgram, LaunchConfig, LaunchSettings, Scheme } from "@/lib/backend/toolbox"
import { useToolboxStore } from "@/stores/toolboxStore"
import { AutopickupTab, IslandTab, SkillCdTab } from "./EnhanceTabs"
import { errorText } from "./errors"
import { NumberInput, PathInput, Setting, SettingList, TextInput, Toggle } from "./fields"
import { displayMode, ImportButton, withDisplayMode } from "./LaunchHero"

const t = text.toolbox
const s = t.settings
const TABS = ["options", "linked", "advanced", "island", "autopickup", "cd"] as const
type Tab = (typeof TABS)[number]

/** What a tab panel edits: the draft, and how a launch setting or a setting of the page is changed. */
export type Editor = {
  draft: LaunchConfig
  schemes: Scheme[]
  set: (patch: Partial<LaunchSettings>) => void
  /** One setting changed by its key, for the lists of switches. */
  patch: <K extends keyof LaunchSettings>(key: K, value: LaunchSettings[K]) => void
  setConfig: (patch: Partial<LaunchConfig>) => void
}

/**
 * Rows that belong together, one below the other. The settings sit beside
 * the account card, so a second column would squeeze long labels and
 * controls such as the server scheme and paths.
 */
export function Columns({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-1 gap-y-3">{children}</div>
}

/** A bare switch, for a row whose control is more than the switch. */
export function ToggleSwitch({
  title,
  checked,
  onChange,
}: {
  title: string
  checked: boolean
  onChange: (on: boolean) => void
}) {
  return <Switch checked={checked} label={title} onChange={onChange} />
}

/**
 * Every launch setting under tabs; each change is saved at once. The content
 * the enhancements need is shown and imported here too.
 */
export function SettingsCard() {
  const view = useToolboxStore(st => st.view)
  const draft = useToolboxStore(st => st.draft)
  const loadError = useToolboxStore(st => st.loadError)
  const saving = useToolboxStore(st => st.saving)
  const saveError = useToolboxStore(st => st.saveError)
  const contentError = useToolboxStore(st => st.contentError)
  const content = useToolboxStore(st => st.content)
  const status = useToolboxStore(st => st.status)
  const [tab, setTab] = useState<Tab>("options")
  const title = s.title
  if (loadError || !view || !draft)
    return (
      <Panel>
        <CardHeader title={title} />
        {loadError && (
          <Notice
            tone="err"
            title={errorText(loadError)}
            actions={
              <Button
                variant="outline"
                size="sm"
                className="btn-s"
                onPress={() => void useToolboxStore.getState().load()}
              >
                {s.retry}
              </Button>
            }
          />
        )}
      </Panel>
    )
  const set = (patch: Partial<LaunchSettings>) =>
    useToolboxStore.getState().change(d => ({ ...d, launch: { ...d.launch, ...patch } }))
  const patch = <K extends keyof LaunchSettings>(key: K, value: LaunchSettings[K]) =>
    useToolboxStore.getState().change(d => {
      const launch = { ...d.launch }
      Object.assign(launch, { [key]: value })
      return { ...d, launch }
    })
  const setConfig = (patch: Partial<LaunchConfig>) => useToolboxStore.getState().change(patch)
  const editor: Editor = { draft, schemes: view.schemes, set, patch, setConfig }
  const missing = [
    !content?.fulltrust && t.content.fulltrust,
    content?.islandVersions.length === 0 && t.content.island,
    !content?.autopickup && t.content.autopickup,
    !content?.displayCd && t.content.cd,
  ].filter((item): item is string => typeof item === "string")
  return (
    <Panel className="gap-3">
      <CardHeader title={title}>
        {saving ? (
          <span className="text-[12px] text-muted">{s.saving}</span>
        ) : (
          <StatusDot tone={saveError ? "bad" : "ok"}>
            {saveError ? s.saveFailed : s.autoSave}
          </StatusDot>
        )}
        {content && (
          <Tip
            bubbleClassName="w-[360px]"
            content={
              <span className="flex flex-col gap-1">
                <span className="break-all">{t.content.dir(content.dir)}</span>
                <span>
                  {t.content.versions}
                  {content.islandVersions.length > 0
                    ? content.islandVersions.join(", ")
                    : t.content.noVersions}
                </span>
                <span>{t.content.hint}</span>
              </span>
            }
          >
            <Tag tone={missing.length === 0 ? "ok" : "warn"} className="cursor-help">
              {missing.length === 0 ? t.content.ready : t.missing(missing.join(" / "))}
            </Tag>
          </Tip>
        )}
        <ImportButton />
      </CardHeader>
      {(saveError || contentError) && (
        <Notice
          tone="err"
          title={saveError ? s.saveFailed : t.content.readFailed}
          detail={errorText(saveError ?? contentError ?? { kind: "", message: "" })}
        />
      )}
      {status && !status.elevated && (
        <Notice tone="warn" title={s.needsElevation} detail={t.needsElevation} />
      )}
      <Segmented
        mode="tab"
        idBase="toolbox"
        label={title}
        value={tab}
        size="s"
        className="self-start"
        options={TABS.map(value => ({ value, label: s.tabs[value] }))}
        onPick={value => setTab(value)}
      />
      <TabFrame
        value={tab}
        order={TABS}
        idBase="toolbox"
        render={value => {
          switch (value) {
            case "options":
              return <OptionsTab {...editor} />
            case "linked":
              return <LinkedTab {...editor} />
            case "advanced":
              return <AdvancedTab {...editor} />
            case "island":
              return <IslandTab {...editor} />
            case "autopickup":
              return <AutopickupTab {...editor} />
            case "cd":
              return <SkillCdTab {...editor} />
          }
        }}
      />
    </Panel>
  )
}

function OptionsTab({ draft, schemes, set }: Editor) {
  const settings = draft.launch
  return (
    <Columns>
      <SettingList>
        <Setting title={s.displayMode} hint={s.displayModeHint}>
          <Segmented
            label={s.displayMode}
            size="s"
            value={displayMode(settings)}
            options={(["fullscreen", "borderless", "exclusive"] as const).map(mode => ({
              value: mode,
              label: s.modes[mode],
            }))}
            onPick={mode => set(withDisplayMode(mode))}
          />
        </Setting>
        <Setting title={s.width} hint={s.resolutionHint}>
          {settings.widthEnabled && (
            <NumberInput
              value={settings.screenWidth}
              label={s.width}
              min={320}
              max={16384}
              unit="px"
              onCommit={screenWidth => set({ screenWidth })}
            />
          )}
          <ToggleSwitch
            title={s.width}
            checked={settings.widthEnabled}
            onChange={widthEnabled => set({ widthEnabled })}
          />
        </Setting>
        <Setting title={s.height} hint={s.resolutionHint}>
          {settings.heightEnabled && (
            <NumberInput
              value={settings.screenHeight}
              label={s.height}
              min={200}
              max={16384}
              unit="px"
              onCommit={screenHeight => set({ screenHeight })}
            />
          )}
          <ToggleSwitch
            title={s.height}
            checked={settings.heightEnabled}
            onChange={heightEnabled => set({ heightEnabled })}
          />
        </Setting>
        <Setting title={s.monitor} hint={s.monitorHint}>
          {settings.monitorEnabled && (
            <NumberInput
              value={settings.monitor}
              label={s.monitor}
              min={1}
              max={64}
              onCommit={monitor => set({ monitor })}
            />
          )}
          <ToggleSwitch
            title={s.monitor}
            checked={settings.monitorEnabled}
            onChange={monitorEnabled => set({ monitorEnabled })}
          />
        </Setting>
      </SettingList>
      <SettingList>
        <Setting title={s.scheme} hint={s.schemeHint}>
          <LabeledSelect
            label={s.scheme}
            size="s"
            value={settings.scheme}
            fitList
            className="w-72 max-w-full"
            options={[
              { value: "", label: s.schemeKeep },
              ...schemes.map(scheme => ({
                value: scheme.id,
                label: scheme.label,
                group: scheme.isOversea ? t.region.os : t.region.cn,
              })),
            ]}
            onChange={scheme => set({ scheme })}
          />
        </Setting>
        <Setting title={s.platform} hint={s.platformHint}>
          <Segmented
            label={s.platform}
            size="s"
            disabled={!settings.platformEnabled}
            value={settings.platformType === "ANDROID" ? "ANDROID" : "PC"}
            options={(["PC", "ANDROID"] as const).map(value => ({
              value,
              label: s.platforms[value],
            }))}
            onPick={platformType => set({ platformType })}
          />
          <ToggleSwitch
            title={s.platform}
            checked={settings.platformEnabled}
            onChange={platformEnabled => set({ platformEnabled })}
          />
        </Setting>
        <Setting title={s.touch}>
          <ToggleSwitch
            title={s.touch}
            checked={settings.usingTouchScreen}
            onChange={usingTouchScreen => set({ usingTouchScreen })}
          />
        </Setting>
      </SettingList>
    </Columns>
  )
}

function LinkedTab({ draft, set }: Editor) {
  const settings = draft.launch
  const account = useToolboxStore(st => st.auth?.account ?? null)
  const noRole =
    account === null || !account.roles.some(role => role.gameUid === account.selectedUid)
  return (
    <Columns>
      <SettingList>
        <Toggle
          title={s.hoyolabLogin}
          hint={s.hoyolabLoginHint}
          checked={settings.useHoyolabAccount}
          disabledHint={noRole ? s.hoyolabNoAccount : undefined}
          onChange={useHoyolabAccount => set({ useHoyolabAccount })}
        />
      </SettingList>
      <SettingList>
        <Toggle
          title={s.bettergi}
          checked={settings.bettergiEnabled}
          onChange={bettergiEnabled => set({ bettergiEnabled })}
        />
        {settings.bettergiEnabled && (
          <Setting title={s.bettergiPath} hint={s.bettergiPathHint}>
            <PathInput
              value={settings.bettergiPath}
              label={s.bettergiPath}
              placeholder={s.programPlaceholder}
              onCommit={bettergiPath => set({ bettergiPath })}
            />
          </Setting>
        )}
      </SettingList>
    </Columns>
  )
}

function AdvancedTab({ draft, setConfig }: Editor) {
  const programs = draft.delayedPrograms
  const withPrograms = (delayedPrograms: DelayedProgram[]) => setConfig({ delayedPrograms })
  return (
    <Columns>
      <SettingList>
        <Toggle
          title={s.advanced}
          hint={s.advancedHint}
          checked={draft.advancedStartEnabled}
          onChange={advancedStartEnabled => setConfig({ advancedStartEnabled })}
        />
        {draft.advancedStartEnabled && (
          <Setting title={s.advancedProgram}>
            <PathInput
              value={draft.advancedStartProgram}
              label={s.advancedProgram}
              placeholder={s.programPlaceholder}
              onCommit={advancedStartProgram => setConfig({ advancedStartProgram })}
            />
          </Setting>
        )}
      </SettingList>
      <SettingList>
        <Toggle
          title={s.delayed}
          hint={s.delayedHint}
          checked={draft.delayedOnGameLaunch}
          onChange={delayedOnGameLaunch => setConfig({ delayedOnGameLaunch })}
        />
        {draft.delayedOnGameLaunch &&
          programs.map((program, index) => (
            <Setting
              key={`${program.path}|${program.name}`}
              title={program.name || s.newProgram}
              className="flex-wrap"
            >
              <TextInput
                value={program.name}
                label={s.delayName}
                placeholder={s.newProgram}
                onCommit={name => withPrograms(replace(programs, index, { ...program, name }))}
              />
              <PathInput
                value={program.path}
                label={s.delayPath}
                placeholder={s.programPlaceholder}
                onCommit={path => withPrograms(replace(programs, index, { ...program, path }))}
              />
              <NumberInput
                value={program.delaySeconds}
                label={s.delaySeconds}
                min={0}
                max={86400}
                unit="s"
                onCommit={delaySeconds =>
                  withPrograms(replace(programs, index, { ...program, delaySeconds }))
                }
              />
              <Button
                variant="ghost"
                size="sm"
                className="btn-s"
                aria-label={s.removeProgram}
                onPress={() => withPrograms(programs.filter((_, i) => i !== index))}
              >
                <X aria-hidden className="size-4" />
              </Button>
            </Setting>
          ))}
        {draft.delayedOnGameLaunch && (
          <div>
            <Button
              variant="ghost"
              size="sm"
              className="btn-s gap-1"
              onPress={() => withPrograms([...programs, { name: "", path: "", delaySeconds: 0 }])}
            >
              <Plus aria-hidden className="size-4" />
              {s.addProgram}
            </Button>
          </div>
        )}
      </SettingList>
    </Columns>
  )
}

function replace<T>(list: T[], index: number, item: T) {
  return list.map((old, i) => (i === index ? item : old))
}
