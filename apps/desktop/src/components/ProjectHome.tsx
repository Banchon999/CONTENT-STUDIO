import { useState } from "react";
import type { RecentProject } from "../api";
import { useI18n } from "../i18n";

type Props = {
  recent: RecentProject[];
  projectsRoot?: string;
  onCreate: (name: string) => void;
  onOpenDir: (dir: string) => void;
  onBrowse?: () => void;
  onUnpack: () => void;
};

export function ProjectHome({ recent, projectsRoot, onCreate, onOpenDir, onBrowse, onUnpack }: Props) {
  const { t, lang } = useI18n();
  const [name, setName] = useState("");
  const trimmed = name.trim();
  const fmt = new Intl.DateTimeFormat(lang === "th" ? "th-TH" : "en-GB", { dateStyle: "medium", timeStyle: "short" });
  return (
    <section className="home">
      <div className="home-card">
        <h2>{t("home.new")}</h2>
        <form
          className="create"
          onSubmit={(e) => {
            e.preventDefault();
            if (trimmed) {
              onCreate(trimmed);
              setName("");
            }
          }}
        >
          <input value={name} placeholder={t("home.namePlaceholder")} onChange={(e) => setName(e.target.value)} autoFocus />
          <button type="submit" className="primary" disabled={!trimmed}>
            {t("home.create")}
          </button>
        </form>
        {projectsRoot && <p className="hint">{t("home.where", { dir: projectsRoot })}</p>}
        <div className="home-actions">
          {onBrowse && <button onClick={onBrowse}>{t("home.open")}</button>}
          <button onClick={onUnpack}>{t("home.unpack")}</button>
        </div>
      </div>
      <div className="home-card">
        <h2>{t("home.recent")}</h2>
        {recent.length === 0 ? (
          <p className="hint">{t("home.empty")}</p>
        ) : (
          <ul className="recent">
            {recent.map((r) => (
              <li key={r.id}>
                <button className={`recent-item${r.missing ? " is-missing" : ""}`} disabled={r.missing} title={r.dir} onClick={() => onOpenDir(r.dir)}>
                  <span className="recent-name">{r.name}</span>
                  <span className="recent-meta">{r.missing ? t("home.missing") : fmt.format(new Date(r.opened_at))}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}
