// @vitest-environment jsdom
import { describe, expect, it, vi, afterEach } from "vitest";
import { cleanup, fireEvent, screen } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { ProjectHome } from "./ProjectHome";
import { renderWithI18n } from "./test-utils";

const recent = [
  { id: "A", name: "คลิปแมว", dir: "/p/A.acsproj", opened_at: "2026-12-01T10:00:00Z", missing: false },
  { id: "B", name: "โปรเจกต์เก่า", dir: "/gone/B.acsproj", opened_at: "2026-11-01T10:00:00Z", missing: true },
];

describe("ProjectHome", () => {
  afterEach(cleanup);

  it("lists recent projects and marks missing ones", () => {
    const onOpen = vi.fn();
    renderWithI18n(<ProjectHome recent={recent} onCreate={() => {}} onOpenDir={onOpen} onUnpack={() => {}} />);
    const ok = screen.getByRole("button", { name: /คลิปแมว/ });
    const gone = screen.getByRole("button", { name: /โปรเจกต์เก่า/ });
    expect(gone.hasAttribute("disabled")).toBe(true);
    expect(gone.textContent).toContain("ไม่พบโฟลเดอร์");
    expect(ok.textContent).not.toContain("ไม่พบโฟลเดอร์");
    fireEvent.click(ok);
    expect(onOpen).toHaveBeenCalledWith("/p/A.acsproj");
  });

  it("creates a project with the typed name, not with a blank one", () => {
    const onCreate = vi.fn();
    renderWithI18n(<ProjectHome recent={[]} onCreate={onCreate} onOpenDir={() => {}} onUnpack={() => {}} />);
    const create = screen.getByRole("button", { name: "สร้าง" });
    expect(create.hasAttribute("disabled")).toBe(true);
    fireEvent.change(screen.getByPlaceholderText("ชื่อโปรเจกต์"), { target: { value: "  ซีรีส์ใหม่ " } });
    fireEvent.click(create);
    expect(onCreate).toHaveBeenCalledWith("ซีรีส์ใหม่");
    expect(screen.getByText("ยังไม่มีโปรเจกต์ที่เปิดล่าสุด")).toBeTruthy();
  });
});
