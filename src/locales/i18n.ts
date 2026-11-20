import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import { resources, type UiLocaleCode } from './resources'

function detectInitialLocale(): UiLocaleCode {
  if (typeof window !== 'undefined') {
    const saved = window.localStorage.getItem('nte-locale')
    if (saved && saved in resources) {
      return (saved === 'zh-CN' ? 'zh-Hans' : saved) as UiLocaleCode
    }
    const nav = window.navigator.language || 'en'
    if (nav.startsWith('zh-TW') || nav.startsWith('zh-HK') || nav.startsWith('zh-Hant')) {
      return 'zh-Hant'
    }
    if (nav.startsWith('zh')) return 'zh-Hans'
    const short = nav.slice(0, 2)
    if (short in resources) return short as UiLocaleCode
  }
  return 'zh-Hans'
}

void i18n.use(initReactI18next).init({
  resources,
  lng: detectInitialLocale(),
  fallbackLng: 'en',
  interpolation: {
    escapeValue: false,
  },
})

export default i18n
