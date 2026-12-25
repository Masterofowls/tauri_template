import { type Language, useDesktop } from '@desktop/ui';
import { useEffect } from 'react';
import en from './locales/en.json';
import ru from './locales/ru.json';

export type TextKey = keyof typeof en;
export type Texts = (key: TextKey, values?: Record<string, string>) => string;

const LOCALES: Record<Language, Record<TextKey, string>> = { en, ru };

export function useTexts(): Texts {
  const { language } = useDesktop();
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  return (key, values = {}) =>
    LOCALES[language][key].replace(/\{(\w+)\}/g, (match, name) => values[name] ?? match);
}
