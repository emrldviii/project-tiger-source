// SPDX-FileCopyrightText: Copyright 2026 D1 Reimagined contributors
// SPDX-License-Identifier: GPL-2.0-or-later
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { guardianNameOk, type ClientAction, type ServersState } from "@/bridge/messages";
import { Choices, SettingsFrame, type Option, type SettingsNav } from "./settingsParts";

interface ServersScreenProps {
  state: ServersState | null;  // null until the host answers settings/get-servers
  onAction: (action: ClientAction) => void;
  nav: SettingsNav;
}

const SERVERS: Option<ServersState["servers"]>[] = [
  { value: "hosted", label: "Our servers (recommended)" },
  { value: "local", label: "This PC" },
];

export function ServersScreen({ state, onAction, nav }: ServersScreenProps) {
  const [name, setName] = useState(state?.guardian ?? "");
  const [sure, setSure] = useState(false);      // "Start over" was pressed: are you sure?
  const [asking, setAsking] = useState(false);  // a new name is with the servers
  const saved = state?.guardian ?? "";
  // Every answer ends the wait. Only a new name on the host replaces the box: a refused one stays, to correct it, and so does one half typed
  // while the servers are switched.
  useEffect(() => { setAsking(false); setSure(false); }, [state]);
  useEffect(() => { setName(saved); }, [saved]);

  const changed = state !== null && saved !== "" && name !== saved;
  const canSave = changed && guardianNameOk(name) && !asking;
  const rename = () => { if (canSave) { setAsking(true); onAction({ type: "settings/rename-guardian", payload: { name } }); } };

  return (
    <SettingsFrame tab="servers" dirty={changed} ready={state !== null} nav={nav} onSave={rename} note="These apply at once.">
      {state ? (
        <>
          <Choices
            title="Servers"
            options={state.thisPcWhy ? SERVERS.filter((s) => s.value === "hosted" || s.value === state.servers) : SERVERS}
            value={state.servers}
            onChange={(servers) => onAction({ type: "settings/set-servers", payload: { servers } })}
          />
          <p className="-mt-3 mb-5 text-xs text-muted">
            {state.thisPcWhy || "\"This PC\" needs the one-time network setup and prepared game data."} Setup prepares what is chosen here. Each Play button on the home
            screen chooses its own servers.
          </p>
          <div className="mb-5">
            <label htmlFor="guardian" className="mb-2 block text-sm font-semibold">Guardian name</label>
            {saved === "" ? (
              <p className="text-sm text-muted">You choose a name the first time you play on our servers.</p>
            ) : (
              <>
                <div className="flex flex-wrap items-center gap-3">
                  <input
                    id="guardian"
                    value={name}
                    maxLength={16}
                    autoComplete="off"
                    spellCheck={false}
                    disabled={asking || state.renameWhy !== ""}
                    aria-invalid={changed && !guardianNameOk(name)}
                    aria-describedby="guardian-note"
                    onChange={(e) => setName(e.target.value.trim())}
                    className="h-9 w-56 rounded-md border border-border bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-50"
                  />
                  <Button type="submit" disabled={!canSave}>Change name</Button>
                  {changed ? <Button variant="outline" disabled={asking} onClick={() => setName(saved)}>Cancel</Button> : null}
                </div>
                <p id="guardian-note" className={changed && !guardianNameOk(name) ? "mt-1 text-xs text-accent" : "mt-1 text-xs text-muted"}>
                  {state.renameWhy || "The name other players see on our servers. 3 to 16 letters, digits, _ or -."}
                </p>
              </>
            )}
          </div>
          {state.servers === "local" ? (
            <section aria-labelledby="new-guardian" className="mb-5">
              <h2 id="new-guardian" className="mb-2 text-sm font-semibold">New Guardian on This PC</h2>
              {sure ? (
                <div role="alertdialog" aria-labelledby="sure" aria-describedby="sure-text" className="rounded-md border border-accent p-4">
                  <h3 id="sure" className="text-sm font-semibold">Start over on This PC?</h3>
                  <p id="sure-text" className="mb-3 mt-1 text-sm text-muted">
                    Your This PC Guardian (gear and progress) is set aside, and the next Play on This PC opens character creation. Nothing is deleted, and your Guardian on our servers stays as it is.
                  </p>
                  <div className="flex flex-wrap gap-3">
                    <Button autoFocus onClick={() => setSure(false)}>Keep my Guardian</Button>
                    <Button variant="outline" onClick={() => { setSure(false); onAction({ type: "settings/start-over", payload: { confirmed: true } }); }}>Start over</Button>
                  </div>
                </div>
              ) : (
                <Button variant="outline" onClick={() => setSure(true)}>Start over on This PC...</Button>
              )}
            </section>
          ) : null}
          <div className="flex flex-wrap items-center gap-3">
            <Button variant="outline" onClick={nav.onBack}>Back</Button>
            <p role="status" className="text-sm">{asking ? "Asking the servers..." : state.error || (changed ? "" : state.notice)}</p>
          </div>
        </>
      ) : null}
    </SettingsFrame>
  );
}
