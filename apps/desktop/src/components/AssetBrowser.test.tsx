// @vitest-environment jsdom
import { describe, expect, it, vi, afterEach, beforeEach } from "vitest";
import { cleanup, fireEvent, screen } from "@testing-library/react";

const invoke = vi.fn();
const dialogOpen = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a), convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: (...a: unknown[]) => dialogOpen(...a) }));

import { renderHook, act, waitFor } from "@testing-library/react";
import { AssetBrowser, useImport } from "./AssetBrowser";
import { I18nProvider } from "../i18n";
import { renderWithI18n } from "./test-utils";
import type { AssetView } from "../api";

const TICKS = 705_600_000;
const video: AssetView = {
  id: "V1", file_name: "คลิป ทดสอบ.mp4", storage: "project", path: "/p/assets/คลิป ทดสอบ.mp4", size: 1000,
  media: { kind: "video", duration_ticks: 2 * TICKS, width: 640, height: 360, fps: { num: 30, den: 1 }, vfr: false,
    video_codec: "h264", audio_codec: "aac", channels: 2, sample_rate: 48000 },
  thumbnail: "/cache/A/thumbs/V1.jpg",
};
const audio: AssetView = {
  ...video, id: "A1", file_name: "เพลง.wav", thumbnail: null,
  media: { ...video.media, kind: "audio", width: null, height: null, fps: null, duration_ticks: 75 * TICKS },
};

describe("AssetBrowser", () => {
  beforeEach(() => { invoke.mockReset(); dialogOpen.mockReset(); });
  afterEach(cleanup);

  it("renders a card per asset with duration and resolution", () => {
    const onSelect = vi.fn();
    renderWithI18n(<AssetBrowser projectId="P" assets={[video, audio]} selected={null} onSelect={onSelect} onImported={() => {}} onMessage={() => {}} />);
    const cards = screen.getAllByRole("listitem");
    expect(cards).toHaveLength(2);
    expect(cards[0].textContent).toContain("0:02");
    expect(cards[0].textContent).toContain("640×360");
    expect(cards[0].textContent).toContain("วิดีโอ");
    expect(cards[0].querySelector("img")!.getAttribute("src")).toBe("asset:///cache/A/thumbs/V1.jpg");
    expect(cards[1].textContent).toContain("1:15");
    expect(cards[1].textContent).toContain("เสียง");
    fireEvent.click(screen.getByRole("button", { name: /คลิป ทดสอบ/ }));
    expect(onSelect).toHaveBeenCalledWith("V1");
  });

  it("shows the localized message for each rejected file and keeps the good ones", async () => {
    dialogOpen.mockResolvedValue(["/x/a.mp4", "/x/notes.mp4"]);
    invoke.mockResolvedValue([
      { path: "/x/a.mp4", asset: video, error: null },
      { path: "/x/notes.mp4", asset: null, error: { code: "not_media", message: "\"notes.mp4\" ไม่ใช่ไฟล์วิดีโอ เสียง หรือรูปภาพที่เปิดได้" } },
    ]);
    const onImported = vi.fn();
    const onMessage = vi.fn();
    renderWithI18n(<AssetBrowser projectId="P" assets={[]} selected={null} onSelect={() => {}} onImported={onImported} onMessage={onMessage} />);
    expect(screen.getByText(/ยังไม่มีสื่อ/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "นำเข้าไฟล์…" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("ไม่ใช่ไฟล์วิดีโอ");
    expect(invoke).toHaveBeenCalledWith("asset_import", { projectId: "P", paths: ["/x/a.mp4", "/x/notes.mp4"], mode: "copy" });
    expect(onImported).toHaveBeenCalled();
    expect(onMessage).toHaveBeenCalledWith(expect.stringContaining("1"));
  });

  it("an import that fails entirely shows its error", async () => {
    dialogOpen.mockResolvedValue("/x/a.mp4");
    invoke.mockRejectedValue({ code: "ffmpeg_missing", message: "ไม่พบ FFmpeg — ติดตั้ง FFmpeg แล้วเปิดแอปใหม่" });
    renderWithI18n(<AssetBrowser projectId="P" assets={[]} selected={null} onSelect={() => {}} onImported={() => {}} onMessage={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "นำเข้าไฟล์…" }));
    expect((await screen.findByRole("alert")).textContent).toContain("ไม่พบ FFmpeg");
  });

  it("rejected files from a drop are reported too (not only through the dialog)", async () => {
    invoke.mockResolvedValue([{ path: "/x/empty.mp4", asset: null, error: { code: "not_media", message: "\"empty.mp4\" ไม่ใช่ไฟล์วิดีโอ" } }]);
    const onMessage = vi.fn();
    const { result } = renderHook(() => useImport("P", () => {}, onMessage), { wrapper: ({ children }) => <I18nProvider>{children}</I18nProvider> });
    await act(() => result.current.run(["/x/empty.mp4"], "copy"));
    expect(onMessage).toHaveBeenCalledWith(expect.stringContaining("empty.mp4"), "error");
  });

  it("asks for a missing thumbnail (e.g. after moving the project to the other PC) and shows it", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "asset_thumbnail" ? Promise.resolve("/cache/P/thumbs/V1.jpg") : Promise.resolve(null)));
    renderWithI18n(<AssetBrowser projectId="P" assets={[{ ...video, thumbnail: null }, audio]} selected={null} onSelect={() => {}} onImported={() => {}} onMessage={() => {}} />);
    await waitFor(() => expect(screen.getAllByRole("listitem")[0].querySelector("img")?.getAttribute("src")).toBe("asset:///cache/P/thumbs/V1.jpg"));
    expect(invoke).toHaveBeenCalledWith("asset_thumbnail", { projectId: "P", assetId: "V1" });
    expect(invoke).not.toHaveBeenCalledWith("asset_thumbnail", { projectId: "P", assetId: "A1" });
  });
});
