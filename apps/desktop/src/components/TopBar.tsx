import { api, type ProjectSummary } from "../api";
import { useI18n, type Lang } from "../i18n";

type Props = {
  projects: ProjectSummary[];
  /** Open project id, or null for the home tab. */
  active: string | null;
  onSelect: (id: string | null) => void;
  onClose: (id: string) => void;
};

export function TopBar({ projects, active, onSelect, onClose }: Props) {
  const { t, lang, setLang } = useI18n();
  const switchTo = (l: Lang) => {
    if (l === lang) return;
    setLang(l);
    api.setLanguage(l).catch(() => {});
  };
  return (
    <header className="topbar">
      <div className="brand" aria-hidden>
        <span className="brand-mark">▶</span> {t("app.title")}
      </div>
      <nav className="tabs" role="tablist" aria-label={t("tabs.label")}>
        <button role="tab" aria-selected={active === null} className="tab tab-home" onClick={() => onSelect(null)}>
          ⌂ {t("tabs.home")}
        </button>
        {projects.map((p) => (
          <div key={p.id} className={`tab-wrap${active === p.id ? " is-active" : ""}`}>
            <button role="tab" aria-selected={active === p.id} className="tab" title={p.dir} onClick={() => onSelect(p.id)}>
              {p.name}
            </button>
            <button
              className="tab-close"
              aria-label={t("tabs.close", { name: p.name })}
              onClick={(e) => {
                e.stopPropagation();
                onClose(p.id);
              }}
            >
              ×
            </button>
          </div>
        ))}
      </nav>
      <div className="lang" role="group" aria-label={t("lang.label")}>
        {(["th", "en"] as const).map((l) => (
          <button key={l} aria-pressed={lang === l} className={lang === l ? "is-on" : ""} onClick={() => switchTo(l)}>
            {l.toUpperCase()}
          </button>
        ))}
      </div>
    </header>
  );
}
