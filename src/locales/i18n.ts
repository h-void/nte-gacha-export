import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { resources, UI_LOCALES, type UiLocaleCode } from "./resources";

export type LocaleSetting = "auto" | UiLocaleCode;

function isUiLocaleCode(value: string): value is UiLocaleCode {
  return UI_LOCALES.some((item) => item.code === value);
}

export function detectSystemLocale(): UiLocaleCode {
  if (typeof window !== "undefined") {
    const nav = (window.navigator.language || "en").toLowerCase();
    if (
      nav.startsWith("zh-tw") ||
      nav.startsWith("zh-hk") ||
      nav.startsWith("zh-mo") ||
      nav.startsWith("zh-hant")
    ) {
      return "zh-Hant";
    }
    if (nav.startsWith("zh")) return "zh-Hans";
    const short = nav.slice(0, 2);
    if (isUiLocaleCode(short)) return short;
  }
  return "zh-Hans";
}

export function loadSavedLocaleSetting(): LocaleSetting {
  if (typeof window !== "undefined") {
    const saved = window.localStorage.getItem("nte-locale");
    if (!saved || saved === "auto") return "auto";
    if (saved === "zh-CN") return "zh-Hans";
    if (isUiLocaleCode(saved)) return saved;
  }
  return "auto";
}

export function resolveUiLocale(setting: LocaleSetting): UiLocaleCode {
  return setting === "auto" ? detectSystemLocale() : setting;
}

void i18n.use(initReactI18next).init({
  resources,
  lng: resolveUiLocale(loadSavedLocaleSetting()),
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

export default i18n;
