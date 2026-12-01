// @vitest-environment jsdom
import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import { cleanup, fireEvent, screen } from "@testing-library/react";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a), convertFileSrc: (p: string) => `asset://${p}` }));

import { TopBar } from "./TopBar";
import { renderWithI18n } from "./test-utils";

const projects = [
  { id: "A", name: "คลิปแมว", dir: "/p/A.acsproj", revision: 3 },
  { id: "B", name: "รีวิวมือถือ", dir: "/p/B.acsproj", revision: 1 },
];

describe("TopBar", () => {
  beforeEach(() => invoke.mockReset().mockResolvedValue(undefined));
  afterEach(cleanup);

  it("shows a tab per open project and the home tab", () => {
    const onSelect = vi.fn();
    renderWithI18n(<TopBar projects={projects} active="A" onSelect={onSelect} onClose={() => {}} />);
    expect(screen.getByRole("tab", { name: /หน้าแรก/ })).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: /รีวิวมือถือ/ }));
    expect(onSelect).toHaveBeenCalledWith("B");
    expect(screen.getByRole("tab", { name: /คลิปแมว/ }).getAttribute("aria-selected")).toBe("true");
  });

  it("switches language and calls set_language", async () => {
    renderWithI18n(<TopBar projects={projects} active={null} onSelect={() => {}} onClose={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "EN" }));
    expect(invoke).toHaveBeenCalledWith("set_language", { lang: "en" });
    expect(await screen.findByRole("tab", { name: /Home/ })).toBeTruthy();
  });

  it("close button closes that project only", () => {
    const onClose = vi.fn();
    const onSelect = vi.fn();
    renderWithI18n(<TopBar projects={projects} active="A" onSelect={onSelect} onClose={onClose} />);
    fireEvent.click(screen.getByRole("button", { name: /ปิด คลิปแมว/ }));
    expect(onClose).toHaveBeenCalledWith("A");
    expect(onSelect).not.toHaveBeenCalled();
  });
});
