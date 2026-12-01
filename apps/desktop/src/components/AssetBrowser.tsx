import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, fileSrc, formatDuration, MEDIA_EXTENSIONS, type AssetView, type ErrorPayload } from "../api";
import { useI18n } from "../i18n";

type Props = {
  projectId: string;
  assets: AssetView[];
  selected: string | null;
  onSelect: (id: string) => void;
  onImported: () => void;
  onMessage: (text: string) => void;
};

const ICON = { video: "🎬", audio: "🎵", image: "🖼" } as const;

export function useImport(projectId: string, onImported: () => void, onMessage: (t: string) => void) {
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
      setErrors(res.flatMap((r) => (r.error ? [r.error] : [])));
      if (ok > 0) onMessage(t("assets.imported", { n: ok }));
      onImported();
    } catch (e) {
      setErrors([{ code: "error", message: errorText(e, t("error.generic")) }]);
    } finally {
      setBusy(false);
    }
  };
  return { busy, errors, run };
}

export function AssetBrowser({ projectId, assets, selected, onSelect, onImported, onMessage }: Props) {
  const { t } = useI18n();
  const { busy, errors, run } = useImport(projectId, onImported, onMessage);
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
            return (
              <li key={a.id} className={`asset-card${selected === a.id ? " is-selected" : ""}`}>
                <button onClick={() => onSelect(a.id)} title={a.path}>
                  <div className="thumb">
                    {a.thumbnail ? <img src={fileSrc(a.thumbnail)} alt="" loading="lazy" /> : <span className="thumb-icon">{ICON[m.kind]}</span>}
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
