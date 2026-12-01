import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, fileSrc, formatDuration, MEDIA_EXTENSIONS, type AssetView, type ErrorPayload } from "../api";
import { useI18n } from "../i18n";

type Props = {
  projectId: string;
  assets: AssetView[];
  selected: string | null;
  onSelect: (id: string) => void;
  onImported: () => void;
  onMessage: (text: string, kind?: "info" | "error") => void;
};

const ICON = { video: "🎬", audio: "🎵", image: "🖼" } as const;

/** Import files (dialog or drop). Every rejected file is also reported through `onMessage(…, "error")`,
 * so imports started by dropping files on the window are never silent. */
export function useImport(projectId: string, onImported: () => void, onMessage: (t: string, kind?: "info" | "error") => void) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [errors, setErrors] = useState<ErrorPayload[]>([]);
  const run = async (paths: string[], mode: "copy" | "link") => {
    if (paths.length === 0) return;
    setBusy(true);
    setErrors([]);
    try {
      const res = await api.assetImport(projectId, paths, mode);
      const ok = res.filter((r) => r.asset).length;
      const rejected = res.flatMap((r) => (r.error ? [r.error] : []));
      setErrors(rejected);
      if (ok > 0) onMessage(t("assets.imported", { n: ok }));
      for (const e of rejected) onMessage(e.message, "error");
      onImported();
    } catch (e) {
      const message = errorText(e, t("error.generic"));
      setErrors([{ code: "error", message }]);
      onMessage(message, "error");
    } finally {
      setBusy(false);
    }
  };
  return { busy, errors, run };
}

export function AssetBrowser({ projectId, assets, selected, onSelect, onImported, onMessage }: Props) {
  const { t } = useI18n();
  const { busy, errors, run } = useImport(projectId, onImported, onMessage);
  // Thumbnails live in this machine's cache: make any that are missing (project from the other PC,
  // cleared cache, app killed mid-import), one at a time in the background.
  const [made, setMade] = useState<Record<string, string>>({});
  useEffect(() => {
    let cancelled = false;
    const missing = assets.filter((a) => !a.thumbnail && a.media.kind !== "audio");
    (async () => {
      for (const a of missing) {
        if (cancelled) return;
        try {
          const path = await api.assetThumbnail(projectId, a.id);
          if (!cancelled && path) setMade((m) => ({ ...m, [a.id]: path }));
        } catch {
          // An unreadable file keeps its icon.
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [projectId, assets]);
  const pick = async (mode: "copy" | "link") => {
    const chosen = await open({ multiple: true, filters: [{ name: t("assets.filter"), extensions: MEDIA_EXTENSIONS }] });
    const paths = chosen == null ? [] : Array.isArray(chosen) ? chosen : [chosen];
    await run(paths, mode);
  };
  return (
    <section className="assets">
      <div className="assets-actions">
        <button className="primary" disabled={busy} onClick={() => pick("copy")}>
          {t("assets.import")}
        </button>
        <button disabled={busy} title={t("assets.linkHint")} onClick={() => pick("link")}>
          {t("assets.link")}
        </button>
      </div>
      {busy && <p className="hint">{t("assets.importing")}</p>}
      {errors.length > 0 && (
        <div role="alert" className="alert">
          <strong>{t("assets.rejected", { n: errors.length })}</strong>
          <ul>
            {errors.map((e, i) => (
              <li key={i}>{e.message}</li>
            ))}
          </ul>
        </div>
      )}
      {assets.length === 0 ? (
        <p className="hint empty">{t("assets.empty")}</p>
      ) : (
        <ul className="asset-grid">
          {assets.map((a) => {
            const m = a.media;
            const res = m.width && m.height ? `${m.width}×${m.height}` : null;
            const thumb = a.thumbnail ?? made[a.id] ?? null;
            return (
              <li key={a.id} className={`asset-card${selected === a.id ? " is-selected" : ""}`}>
                <button onClick={() => onSelect(a.id)} title={a.path}>
                  <div className="thumb">
                    {thumb ? <img src={fileSrc(thumb)} alt="" loading="lazy" /> : <span className="thumb-icon">{ICON[m.kind]}</span>}
                    {m.duration_ticks != null && <span className="badge-duration">{formatDuration(m.duration_ticks)}</span>}
                  </div>
                  <div className="asset-name">{a.file_name}</div>
                  <div className="asset-meta">
                    <span className={`kind kind-${m.kind}`}>{t(`kind.${m.kind}`)}</span>
                    {res && <span>{res}</span>}
                    {a.storage === "external" && <span className="linked">{t("assets.linked")}</span>}
                  </div>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
