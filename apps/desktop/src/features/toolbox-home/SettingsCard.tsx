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
import { text } from "@/i18n"
import type { DelayedProgram, LaunchConfig, LaunchSettings, Scheme } from "@/lib/backend/toolbox"
import { cn } from "@/lib/cn"
import { useToolboxStore } from "@/stores/toolboxStore"
import { AutopickupTab, IslandTab, SkillCdTab } from "./EnhanceTabs"
import { errorText } from "./errors"
import { NumberInput, PathInput, TextInput } from "./fields"
import { Cell, Group, ToggleCell } from "./groups"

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

/** A bare switch, for a cell whose control is more than the switch. */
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
 * Every launch setting under tabs; each change is saved at once. A tab is
 * the feature's switch, then groups of settings that belong together.
 */
export function SettingsCard() {
  const view = useToolboxStore(st => st.view)
  const draft = useToolboxStore(st => st.draft)
  const loadError = useToolboxStore(st => st.loadError)
  const saving = useToolboxStore(st => st.saving)
  const saveError = useToolboxStore(st => st.saveError)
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
      </CardHeader>
      {saveError && <Notice tone="err" title={s.saveFailed} detail={errorText(saveError)} />}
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

/** A number field narrow enough for two of them, with their switches, in one three-column cell. */
const SHORT_NUMBER = "w-24"

function OptionsTab({ draft, schemes, set }: Editor) {
  const settings = draft.launch
  const choice = (title: string, checked: boolean, onChange: (on: boolean) => void) => (
    <span className="flex items-center gap-2 text-[13px]">
      <ToggleSwitch title={title} checked={checked} onChange={onChange} />
      <span>{title}</span>
    </span>
  )
  return (
    <Rows>
      <Group title={s.groups.picture} className="grid-cols-1 gap-y-4">
        <div className="flex flex-wrap items-start gap-x-6 gap-y-2">
          <span className="flex w-28 flex-none flex-col gap-0.5">
            <span className="text-[12px] text-muted" title={s.displayModeHint}>
              {s.displayMode}
            </span>
          </span>
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-5 gap-y-2">
            {choice(s.modes.fullscreen, settings.fullscreen, fullscreen => set({ fullscreen }))}
            {choice(s.modes.borderless, settings.borderless, borderless => set({ borderless }))}
            {choice(s.modes.exclusive, settings.exclusive, exclusive => set({ exclusive }))}
          </div>
        </div>
        <div className="flex flex-wrap items-start gap-x-6 gap-y-2">
          <span className="w-28 flex-none text-[12px] text-muted" title={s.resolutionHint}>
            {s.resolution}
          </span>
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-2">
            <span className="flex items-center gap-2 text-[13px]">
              <ToggleSwitch
                title={s.width}
                checked={settings.widthEnabled}
                onChange={widthEnabled => set({ widthEnabled })}
              />
              <span>{s.width}</span>
            </span>
            <NumberInput
              value={settings.screenWidth}
              label={s.width}
              min={320}
              max={16384}
              disabled={!settings.widthEnabled}
              className={SHORT_NUMBER}
              onCommit={screenWidth => set({ screenWidth })}
            />
            <span aria-hidden className="text-[13px] text-muted">
              ×
            </span>
            <span className="flex items-center gap-2 text-[13px]">
              <ToggleSwitch
                title={s.height}
                checked={settings.heightEnabled}
                onChange={heightEnabled => set({ heightEnabled })}
              />
              <span>{s.height}</span>
            </span>
            <NumberInput
              value={settings.screenHeight}
              label={s.height}
              min={200}
              max={16384}
              disabled={!settings.heightEnabled}
              className={SHORT_NUMBER}
              onCommit={screenHeight => set({ screenHeight })}
            />
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <span className="w-28 flex-none text-[12px] text-muted" title={s.monitorHint}>
            {s.monitor}
          </span>
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-2">
            <ToggleSwitch
              title={s.monitor}
              checked={settings.monitorEnabled}
              onChange={monitorEnabled => set({ monitorEnabled })}
            />
            <NumberInput
              value={settings.monitor}
              label={s.monitor}
              min={1}
              max={64}
              disabled={!settings.monitorEnabled}
              className={SHORT_NUMBER}
              onCommit={monitor => set({ monitor })}
            />
          </div>
        </div>
      </Group>
      <Group title={s.groups.server} className="grid-cols-1 gap-y-3">
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <span className="w-28 flex-none text-[12px] text-muted" title={s.schemeHint}>
            {s.scheme}
          </span>
          <LabeledSelect
            label={s.scheme}
            size="s"
            value={settings.scheme}
            fitList
            className="min-w-0 flex-1"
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
        </div>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <span className="w-28 flex-none text-[12px] text-muted" title={s.platformHint}>
            {s.platform}
          </span>
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-2">
            <ToggleSwitch
              title={s.platform}
              checked={settings.platformEnabled}
              onChange={platformEnabled => set({ platformEnabled })}
            />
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
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <span className="w-28 flex-none text-[12px] text-muted">{s.touch}</span>
          <div className="flex min-w-0 flex-1 items-center">
            <ToggleSwitch
              title={s.touch}
              checked={settings.usingTouchScreen}
              onChange={usingTouchScreen => set({ usingTouchScreen })}
            />
          </div>
        </div>
      </Group>
    </Rows>
  )
}

function LinkedTab({ draft, set }: Editor) {
  const settings = draft.launch
  const account = useToolboxStore(st => st.auth?.account ?? null)
  const noRole =
    account === null || !account.roles.some(role => role.gameUid === account.selectedUid)
  return (
    <Group title={s.tabs.linked} className="grid-cols-1 sm:grid-cols-2">
      <ToggleCell
        title={s.hoyolabLogin}
        hint={s.hoyolabLoginHint}
        checked={settings.useHoyolabAccount}
        disabledHint={noRole ? s.hoyolabNoAccount : undefined}
        onChange={useHoyolabAccount => set({ useHoyolabAccount })}
      />
      <ToggleCell
        title={s.bettergi}
        checked={settings.bettergiEnabled}
        onChange={bettergiEnabled => set({ bettergiEnabled })}
      />
      {settings.bettergiEnabled && (
        <Cell title={s.bettergiPath} hint={s.bettergiPathHint} className="sm:col-span-2">
          <PathInput
            value={settings.bettergiPath}
            label={s.bettergiPath}
            placeholder={s.bettergiPathPlaceholder}
            className="w-full"
            onCommit={bettergiPath => set({ bettergiPath })}
          />
        </Cell>
      )}
    </Group>
  )
}

function AdvancedTab({ draft, setConfig }: Editor) {
  const programs = draft.delayedPrograms
  const withPrograms = (delayedPrograms: DelayedProgram[]) => setConfig({ delayedPrograms })
  return (
    <Group title={s.tabs.advanced} className="grid-cols-1 sm:grid-cols-2">
      <ToggleCell
        title={s.advanced}
        hint={s.advancedHint}
        checked={draft.advancedStartEnabled}
        onChange={advancedStartEnabled => setConfig({ advancedStartEnabled })}
      />
      <ToggleCell
        title={s.delayed}
        hint={s.delayedHint}
        checked={draft.delayedOnGameLaunch}
        onChange={delayedOnGameLaunch => setConfig({ delayedOnGameLaunch })}
      />
      {draft.advancedStartEnabled && (
        <Cell title={s.advancedProgram} className="sm:col-span-2">
          <PathInput
            value={draft.advancedStartProgram}
            label={s.advancedProgram}
            placeholder={s.programPlaceholder}
            className="w-full"
            onCommit={advancedStartProgram => setConfig({ advancedStartProgram })}
          />
        </Cell>
      )}
      {draft.delayedOnGameLaunch && (
        <div className="flex flex-col gap-2 sm:col-span-2">
          {programs.map((program, index) => (
            <ProgramRow
              key={`${program.path}|${program.name}`}
              program={program}
              onChange={next => withPrograms(replace(programs, index, next))}
              onRemove={() => withPrograms(programs.filter((_, i) => i !== index))}
            />
          ))}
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
        </div>
      )}
    </Group>
  )
}

function ProgramRow({
  program,
  onChange,
  onRemove,
}: {
  program: DelayedProgram
  onChange: (program: DelayedProgram) => void
  onRemove: () => void
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <TextInput
        value={program.name}
        label={s.delayName}
        placeholder={s.newProgram}
        className="w-36"
        onCommit={name => onChange({ ...program, name })}
      />
      <PathInput
        value={program.path}
        label={s.delayPath}
        placeholder={s.programPlaceholder}
        className="min-w-[240px] flex-1"
        onCommit={path => onChange({ ...program, path })}
      />
      <NumberInput
        value={program.delaySeconds}
        label={s.delaySeconds}
        min={0}
        max={86400}
        unit="s"
        onCommit={delaySeconds => onChange({ ...program, delaySeconds })}
      />
      <Button
        variant="ghost"
        size="sm"
        className="btn-s"
        aria-label={s.removeProgram}
        onPress={onRemove}
      >
        <X aria-hidden className="size-4" />
      </Button>
    </div>
  )
}

function replace<T>(list: T[], index: number, item: T) {
  return list.map((old, i) => (i === index ? item : old))
}

/** The space a tab's groups fill: one under the other. */
export function Rows({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("flex flex-col gap-3", className)}>{children}</div>
}
