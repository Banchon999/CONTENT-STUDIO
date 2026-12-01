import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { runPreviewB } from "./SpikePreviewB";
import { api, errorText, type AppInfo, type AssetView, type ProjectSummary, type RecentProject, type WorkerState } from "./api";
import { I18nProvider, translate, useI18n, type Lang } from "./i18n";
import { TopBar } from "./components/TopBar";
import { ProjectHome } from "./components/ProjectHome";
import { AssetBrowser, useImport } from "./components/AssetBrowser";
import { Preview } from "./components/Preview";
import { JobsPanel, type LogEntry } from "./components/JobsPanel";

type E2EConfig = { clip: string | null; project_name: string };

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    invoke<string | null>("spike_mode")
      .then((mode) => {
        if (mode === "preview-b") {
          const c = document.createElement("canvas");
          document.body.appendChild(c);
          runPreviewB(c);
        }
      })
      .catch(() => {});
    api.appInfo().then(setInfo).catch(() => setInfo({ version: "?", language: "th", projects_root: "", ffmpeg: false }));
  }, []);
  if (!info) return null;
  return (
    <I18nProvider initial={info.language as Lang}>
      <Studio info={info} />
    </I18nProvider>
  );
}

function Studio({ info }: { info: AppInfo }) {
  const { t, lang } = useI18n();
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [recent, setRecent] = useState<RecentProject[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [assets, setAssets] = useState<AssetView[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [worker, setWorker] = useState<WorkerState>("not_started");
  const [log, setLog] = useState<LogEntry[]>([]);
  const [dropping, setDropping] = useState(false);
  const e2eRef = useRef<{ onPreviewReady?: (a: AssetView) => void; onPreviewError?: (a: AssetView) => void }>({});

  const say = useCallback((text: string, kind: LogEntry["kind"] = "info") => setLog((l) => [...l, { at: new Date(), text, kind }]), []);
  const fail = useCallback((e: unknown) => say(errorText(e, t("error.generic")), "error"), [say, t]);

  const refreshProjects = useCallback(async () => {
    const [open, rec] = await Promise.all([api.projectsOpen(), api.projectsRecent()]);
    setProjects(open);
    setRecent(rec);
    return open;
  }, []);

  const refreshAssets = useCallback(async (id: string | null) => {
    if (!id) return setAssets([]);
    try {
      setAssets(await api.assetsList(id));
    } catch (e) {
      fail(e);
    }
  }, [fail]);

  useEffect(() => {
    refreshProjects().then((open) => setActive((a) => a ?? open[0]?.id ?? null)).catch(fail);
    api.workerStatus().then(setWorker).catch(() => {});
    const un = listen<WorkerState>("worker-status", (e) => setWorker(e.payload));
    requestAnimationFrame(() => invoke("ui_ready").catch(() => {}));
    return () => void un.then((f) => f());
  }, [refreshProjects, fail]);

  useEffect(() => {
    setSelected(null);
    refreshAssets(active);
  }, [active, refreshAssets]);

  const activeProject = projects.find((p) => p.id === active) ?? null;
  const onImported = useCallback(() => {
    refreshAssets(active);
    refreshProjects().catch(() => {});
  }, [active, refreshAssets, refreshProjects]);
  const dropImport = useImport(active ?? "", onImported, say);

  // Drag files from Explorer/Finder onto the window to import them into the open project.
  const dropRef = useRef(dropImport.run);
  dropRef.current = dropImport.run;
  const activeRef = useRef(active);
  activeRef.current = active;
  useEffect(() => {
    let un: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === "enter" || e.payload.type === "over") setDropping(!!activeRef.current);
        else if (e.payload.type === "leave") setDropping(false);
        else if (e.payload.type === "drop") {
          setDropping(false);
          if (activeRef.current) dropRef.current(e.payload.paths, "copy");
        }
      })
      .then((f) => (un = f))
      .catch(() => {});
    return () => un?.();
  }, []);

  const opened = async (p: ProjectSummary) => {
    await refreshProjects();
    setActive(p.id);
  };
  const create = (name: string) => api.projectCreate(name).then(opened).catch(fail);
  const openDir = (dir: string) => api.projectOpen(dir).then(opened).catch(fail);
  const browse = async () => {
    const dir = await open({ directory: true });
    if (typeof dir === "string") openDir(dir);
  };
  const close = async (id: string) => {
    try {
      await api.projectClose(id);
      const open = await refreshProjects();
      if (active === id) setActive(open[0]?.id ?? null);
    } catch (e) {
      fail(e);
    }
  };
  const pack = async () => {
    if (!active) return;
    const dir = await open({ directory: true });
    if (typeof dir !== "string") return;
    say(t("project.packing"));
    try {
      const r = await api.projectPack(active, dir);
      say(t("project.packed", { file: r.file }));
      refreshProjects();
    } catch (e) {
      fail(e);
    }
  };
  const unpack = async () => {
    const file = await open({ filters: [{ name: t("unpack.filter"), extensions: ["acspack", "zip"] }] });
    if (typeof file !== "string") return;
    try {
      let r = await api.projectUnpack(file, false);
      if (r.outcome === "diverged") {
        const keep = await ask(t("unpack.diverged", { local: r.local_revision ?? "?", pack: r.pack_revision ?? "?" }), {
          okLabel: t("unpack.keepBoth"),
          kind: "warning",
        });
        if (!keep) return;
        r = await api.projectUnpack(file, true);
      }
      say(r.outcome === "replaced" ? t("unpack.replaced", { path: r.backup ?? "" }) : t(`unpack.${r.outcome}`));
      await refreshProjects();
      if (r.project) setActive(r.project.id);
    } catch (e) {
      fail(e);
    }
  };

  // Scripted end-to-end check (ACS_E2E_SCRIPT=1): create a project, import a clip, preview it, report.
  useEffect(() => {
    invoke<E2EConfig | null>("e2e_config").then(async (cfg) => {
      if (!cfg?.clip) return;
      const started = performance.now();
      const p = await api.projectCreate(cfg.project_name);
      await opened(p);
      const res = await api.assetImport(p.id, [cfg.clip], "copy");
      const asset = res[0]?.asset;
      await refreshAssets(p.id);
      await refreshProjects();
      if (!asset) {
        invoke("e2e_done", { report: { ok: false, error: res[0]?.error ?? null } });
        return;
      }
      const finish = (a: AssetView, preview: "ok" | "error") => {
        if (a.id !== asset.id || !e2eRef.current.onPreviewReady) return;
        e2eRef.current.onPreviewReady = undefined;
        e2eRef.current.onPreviewError = undefined;
        say(translate(lang, "assets.imported", { n: 1 }));
        setTimeout(() => {
          invoke("e2e_done", {
            report: { ok: preview === "ok", preview, project: p.name, asset: asset.file_name, thumbnail: !!asset.thumbnail, width: asset.media.width, ms: Math.round(performance.now() - started) },
          });
        }, 800);
      };
      e2eRef.current.onPreviewReady = (a) => finish(a, "ok");
      e2eRef.current.onPreviewError = (a) => finish(a, "error");
      setSelected(asset.id);
    }).catch((e) => invoke("e2e_done", { report: { ok: false, error: errorText(e, "e2e") } }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const selectedAsset = assets.find((a) => a.id === selected) ?? null;
  return (
    <div className={`shell${dropping ? " is-dropping" : ""}`}>
      <TopBar projects={projects} active={active} onSelect={setActive} onClose={close} />
      {!info.ffmpeg && <div className="banner" role="alert">{t("ffmpeg.missing")}</div>}
      {activeProject ? (
        <main className="workspace">
          <aside className="sidebar">
            <div className="sidebar-head">
              <h2>{t("side.assets")}</h2>
              <span className="hint">{t("project.revision", { n: activeProject.revision })}</span>
            </div>
            <AssetBrowser projectId={activeProject.id} assets={assets} selected={selected} onSelect={setSelected} onImported={onImported} onMessage={say} />
            <div className="sidebar-foot">
              <button onClick={pack}>{t("project.pack")}</button>
            </div>
          </aside>
          <Preview asset={selectedAsset} onReady={(a) => e2eRef.current.onPreviewReady?.(a)} onError={(a) => e2eRef.current.onPreviewError?.(a)} />
        </main>
      ) : (
        <main className="workspace workspace-home">
          <ProjectHome recent={recent} projectsRoot={info.projects_root} onCreate={create} onOpenDir={openDir} onBrowse={browse} onUnpack={unpack} />
        </main>
      )}
      <JobsPanel worker={worker} log={log} />
    </div>
  );
}
