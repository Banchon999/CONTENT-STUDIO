import type { WorkerState } from "../api";
import { useI18n } from "../i18n";

export type LogEntry = { at: Date; text: string; kind?: "error" | "info" };

export function JobsPanel({ worker, log }: { worker: WorkerState; log: LogEntry[] }) {
  const { t, lang } = useI18n();
  const time = new Intl.DateTimeFormat(lang === "th" ? "th-TH" : "en-GB", { timeStyle: "medium" });
  return (
    <footer className="jobs" aria-label={t("jobs.title")}>
      <div className={`worker worker-${worker}`} data-testid="worker-status">
        <span className="dot" /> {t(`worker.${worker}`)}
      </div>
      <ol className="log" aria-live="polite">
        {log.length === 0 ? (
          <li className="hint">{t("jobs.empty")}</li>
        ) : (
          log
            .slice(-4)
            .reverse()
            .map((e, i) => (
              <li key={i} className={e.kind === "error" ? "is-error" : ""}>
                <time>{time.format(e.at)}</time> {e.text}
              </li>
            ))
        )}
      </ol>
    </footer>
  );
}
