// SPDX-FileCopyrightText: Copyright 2026 D1 Reimagined contributors
// SPDX-License-Identifier: GPL-2.0-or-later
// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ServersState } from "@/bridge/messages";
import { ServersScreen } from "./ServersScreen";

afterEach(cleanup);

const saved: ServersState = { servers: "hosted", thisPcWhy: "", guardian: "Ada_1", renameWhy: "", notice: "", error: "" };
const none = () => undefined;
const nav = { servers: true, onTab: none, onBack: none, onOther: none };
const box = () => screen.getByLabelText<HTMLInputElement>("Guardian name");
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const status = () => screen.getByRole("status").textContent;

describe("ServersScreen", () => {
  it("sends a choice of servers at once and shows what the host says", () => {
    const onAction = vi.fn();
    const { rerender } = render(<ServersScreen state={saved} onAction={onAction} nav={nav} />);
    fireEvent.click(screen.getByLabelText("This PC"));
    expect(onAction.mock.calls).toEqual([[{ type: "settings/set-servers", payload: { servers: "local" } }]]);
    expect(screen.getByLabelText<HTMLInputElement>("Our servers (recommended)").checked).toBe(true);  // until the host has saved it
    rerender(<ServersScreen state={{ ...saved, servers: "local", notice: "Saved." }} onAction={onAction} nav={nav} />);
    expect([screen.getByLabelText<HTMLInputElement>("This PC").checked, status()]).toEqual([true, "Saved."]);
  });

  it("leaves This PC out where it cannot run, and says why", () => {
    render(<ServersScreen state={{ ...saved, thisPcWhy: "This PC needs Windows." }} onAction={none} nav={nav} />);
    expect(screen.queryByLabelText("This PC")).toBeNull();
    expect(screen.getByText(/This PC needs Windows\./)).toBeTruthy();
  });

  it("changes the name once, and keeps a refused one in the box", () => {
    const onAction = vi.fn();
    const { rerender } = render(<ServersScreen state={saved} onAction={onAction} nav={nav} />);
    expect(button("Change name").disabled).toBe(true);
    for (const bad of ["", "ab", "Ada Two", "Ada!"]) {
      fireEvent.change(box(), { target: { value: bad } });
      expect(button("Change name").disabled, bad).toBe(true);
    }
    fireEvent.change(box(), { target: { value: "Bob" } });
    expect(button("Display").disabled).toBe(true);  // the other tabs wait, as on every page
    fireEvent.click(button("Change name"));
    fireEvent.submit(box().form!);
    expect(onAction.mock.calls).toEqual([[{ type: "settings/rename-guardian", payload: { name: "Bob" } }]]);
    expect(status()).toBe("Asking the servers...");
    rerender(<ServersScreen state={{ ...saved, error: "That name is taken." }} onAction={onAction} nav={nav} />);
    expect([box().value, box().disabled, status()]).toEqual(["Bob", false, "That name is taken."]);
    rerender(<ServersScreen state={{ ...saved, guardian: "Bob", notice: "Name changed." }} onAction={onAction} nav={nav} />);
    expect([box().value, button("Change name").disabled, status()]).toEqual(["Bob", true, "Name changed."]);
  });

  it("keeps a half-typed name when the servers are switched", () => {
    const { rerender } = render(<ServersScreen state={saved} onAction={none} nav={nav} />);
    fireEvent.change(box(), { target: { value: "Bo" } });
    rerender(<ServersScreen state={{ ...saved, servers: "local", notice: "Saved." }} onAction={none} nav={nav} />);
    expect([box().value, status()]).toEqual(["Bo", ""]);
    fireEvent.click(button("Cancel"));
    expect([box().value, status()]).toEqual(["Ada_1", "Saved."]);
  });

  it("has no name box without a Guardian, and never a box for the key", () => {
    const { container, rerender } = render(<ServersScreen state={{ ...saved, guardian: "", renameWhy: "Save your tester key first, in Other settings." }} onAction={none} nav={nav} />);
    expect(screen.queryByRole("textbox")).toBeNull();
    rerender(<ServersScreen state={{ ...saved, renameWhy: "Save your tester key first, in Other settings." }} onAction={none} nav={nav} />);
    expect(box().disabled).toBe(true);
    expect(container.querySelectorAll("input:not([type=radio])")).toHaveLength(1);  // the name
    expect(screen.getByText(/Save your tester key first, in Other settings/)).toBeTruthy();
  });

  it("starts over on This PC only, and only after Are you sure", () => {
    const onAction = vi.fn();
    const { rerender } = render(<ServersScreen state={saved} onAction={onAction} nav={nav} />);
    expect(screen.queryByRole("button", { name: /Start over/ })).toBeNull();  // Our servers
    rerender(<ServersScreen state={{ ...saved, servers: "local" }} onAction={onAction} nav={nav} />);
    fireEvent.click(button("Start over on This PC..."));
    expect(screen.getByRole("alertdialog").textContent).toMatch(/Nothing is deleted/);
    expect(document.activeElement).toBe(button("Keep my Guardian"));  // Enter keeps it
    fireEvent.click(button("Keep my Guardian"));
    expect([screen.queryByRole("alertdialog"), onAction.mock.calls.length]).toEqual([null, 0]);
    fireEvent.click(button("Start over on This PC..."));
    fireEvent.click(button("Start over"));
    expect(onAction.mock.calls).toEqual([[{ type: "settings/start-over", payload: { confirmed: true } }]]);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("is a tab only where the install can choose its servers", () => {
    render(<ServersScreen state={saved} onAction={none} nav={{ ...nav, servers: false }} />);
    expect(screen.queryByRole("button", { name: "Servers" })).toBeNull();
  });
});
