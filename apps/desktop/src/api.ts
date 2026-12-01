// Typed wrappers over the Tauri commands in src-tauri/src/commands.rs.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export const TICKS_PER_SECOND = 705_600_000;

export type ErrorPayload = { code: string; message: string };
export type AppInfo = { version: string; language: "th" | "en"; projects_root: string; ffmpeg: boolean };
export type ProjectSummary = { id: string; name: string; dir: string; revision: number };
export type RecentProject = { id: string; name: string; dir: string; opened_at: string; missing: boolean };
export type MediaInfo = {
  kind: "video" | "audio" | "image";
  duration_ticks: number | null;
  width: number | null;
  height: number | null;
  fps: { num: number; den: number } | null;
  vfr: boolean;
  video_codec: string | null;
  audio_codec: string | null;
  channels: number | null;
  sample_rate: number | null;
};
export type AssetView = {
  id: string;
  file_name: string;
  storage: string;
  path: string;
  size: number;
  media: MediaInfo;
  thumbnail: string | null;
};
export type ImportResult = { path: string; asset: AssetView | null; error: ErrorPayload | null };
export type PackResult = { file: string; revision: number };
export type UnpackResult = {
  outcome: "imported" | "replaced" | "diverged" | "up_to_date";
  path: string | null;
  backup: string | null;
  local_revision: number | null;
  pack_revision: number | null;
  project: ProjectSummary | null;
};
export type WorkerState = "not_started" | "starting" | "ready" | "crashed" | "stopped";

export function isErrorPayload(e: unknown): e is ErrorPayload {
  return typeof e === "object" && e !== null && "code" in e && "message" in e;
}

/** A readable message for anything a command can throw. */
export function errorText(e: unknown, fallback: string): string {
  if (isErrorPayload(e)) return e.message;
  if (typeof e === "string") return e;
  return fallback;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  setLanguage: (lang: "th" | "en") => invoke<void>("set_language", { lang }),
  projectCreate: (name: string, parent?: string) => invoke<ProjectSummary>("project_create", { name, parent: parent ?? null }),
  projectOpen: (dir: string) => invoke<ProjectSummary>("project_open", { dir }),
  projectClose: (id: string) => invoke<void>("project_close", { id }),
  projectsOpen: () => invoke<ProjectSummary[]>("projects_open"),
  projectsRecent: () => invoke<RecentProject[]>("projects_recent"),
  assetImport: (projectId: string, paths: string[], mode: "copy" | "link") =>
    invoke<ImportResult[]>("asset_import", { projectId, paths, mode }),
  assetsList: (projectId: string) => invoke<AssetView[]>("assets_list", { projectId }),
  assetThumbnail: (projectId: string, assetId: string) => invoke<string>("asset_thumbnail", { projectId, assetId }),
  projectPack: (projectId: string, outDir: string) => invoke<PackResult>("project_pack", { projectId, outDir }),
  projectUnpack: (file: string, keepCopy: boolean) => invoke<UnpackResult>("project_unpack", { file, keepCopy }),
  workerStatus: () => invoke<WorkerState>("worker_status"),
};

export const fileSrc = (path: string) => convertFileSrc(path);

/** `m:ss` (or `h:mm:ss`) from flicks. */
export function formatDuration(ticks: number | null): string {
  if (ticks == null) return "";
  const total = Math.round(ticks / TICKS_PER_SECOND);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

export const MEDIA_EXTENSIONS = [
  "mp4", "mov", "mkv", "webm", "m4v", "avi", "mts",
  "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus",
  "png", "jpg", "jpeg", "webp", "bmp", "gif",
];
