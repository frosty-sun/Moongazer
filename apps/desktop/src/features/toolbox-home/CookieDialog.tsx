// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

import { AlertDialog, Button } from "@heroui/react"
import { CircleCheck, LoaderCircle } from "lucide-react"
import { useState } from "react"
import { text } from "@/i18n"
import { useToolboxStore } from "@/stores/toolboxStore"
import { errorText } from "./errors"

const a = text.toolbox.account

/** Takes a cookie pasted from the BBS site; it closes once signed in. */
export function CookieDialog({ onClose }: { onClose: () => void }) {
  const [cookie, setCookie] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const login = async () => {
    setBusy(true)
    setError(null)
    const signedIn = await useToolboxStore.getState().cookieLogin(cookie.trim())
    setBusy(false)
    if (signedIn) onClose()
    else setError(errorText(useToolboxStore.getState().authError ?? { kind: "", message: "" }))
  }
  return (
    <AlertDialog
      isOpen
      onOpenChange={open => {
        if (!open && !busy) onClose()
      }}
    >
      <AlertDialog.Backdrop isDismissable isKeyboardDismissDisabled={busy}>
        <AlertDialog.Container>
          <AlertDialog.Dialog className="w-[480px] max-w-full">
            <AlertDialog.Header>
              <AlertDialog.Heading>{a.cookieTitle}</AlertDialog.Heading>
            </AlertDialog.Header>
            <AlertDialog.Body className="flex flex-col gap-2 text-[13px]">
              <p className="text-muted">{a.cookieHint}</p>
              <textarea
                value={cookie}
                onChange={e => setCookie(e.currentTarget.value)}
                aria-label={a.cookieTitle}
                aria-invalid={error !== null}
                placeholder={a.cookiePlaceholder}
                rows={5}
                spellCheck={false}
                className="mg-field resize-none break-all rounded-[8px] border bg-(--field-background) px-3 py-2 font-mono text-[12px] text-foreground"
              />
              {error && (
                <p role="alert" className="text-[12px] text-(--err)">
                  {error}
                </p>
              )}
            </AlertDialog.Body>
            <AlertDialog.Footer>
              <Button variant="tertiary" isDisabled={busy} onPress={onClose}>
                {a.cancel}
              </Button>
              <Button
                variant="primary"
                isDisabled={cookie.trim() === "" || busy}
                onPress={() => void login()}
              >
                {busy ? (
                  <LoaderCircle
                    aria-hidden
                    className="size-4 animate-spin motion-reduce:animate-none"
                  />
                ) : (
                  <CircleCheck aria-hidden className="size-4" />
                )}
                {busy ? a.loggingIn : a.login}
              </Button>
            </AlertDialog.Footer>
          </AlertDialog.Dialog>
        </AlertDialog.Container>
      </AlertDialog.Backdrop>
    </AlertDialog>
  )
}
