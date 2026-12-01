import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import th from "./th.json";
import en from "./en.json";

export type Lang = "th" | "en";
export type Key = keyof typeof th;
const DICTS: Record<Lang, Record<Key, string>> = { th, en };

type Ctx = { lang: Lang; setLang: (l: Lang) => void; t: (k: Key, vars?: Record<string, string | number>) => string };
const I18n = createContext<Ctx | null>(null);

export function translate(lang: Lang, k: Key, vars?: Record<string, string | number>): string {
  let s = DICTS[lang][k] ?? DICTS.th[k] ?? k;
  for (const [name, v] of Object.entries(vars ?? {})) s = s.split(`{${name}}`).join(String(v));
  return s;
}

export function I18nProvider({ initial = "th", children }: { initial?: Lang; children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(initial);
  const t = useCallback((k: Key, vars?: Record<string, string | number>) => translate(lang, k, vars), [lang]);
  const value = useMemo(() => ({ lang, setLang, t }), [lang, t]);
  return <I18n.Provider value={value}>{children}</I18n.Provider>;
}

export function useI18n(): Ctx {
  const c = useContext(I18n);
  if (!c) throw new Error("useI18n outside I18nProvider");
  return c;
}
