// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(join(import.meta.dirname, 'tokens.css'), 'utf8');

function tokens(style: string, theme: string) {
  const selector = `:root[data-style='${style}'][data-theme='${theme}'] {`;
  const block = css.slice(css.indexOf(selector) + selector.length).split('}')[0]!;
  return new Map(
    [...block.matchAll(/--([\w-]+): (#\w{6}|var\([^#]*(#\w{6})\));/g)].map(
      ([, name, value, fallback]) => [name!, fallback ?? value!],
    ),
  );
}

function luminance(color: string) {
  const [r, g, b] = [1, 3, 5].map((start) => {
    const part = Number.parseInt(color.slice(start, start + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(one: string, two: string) {
  const [dark, light] = [luminance(one), luminance(two)].toSorted((a, b) => a - b);
  return (light! + 0.05) / (dark! + 0.05);
}

describe.each(['fluent', 'breeze', 'adwaita'])('%s', (style) => {
  describe.each(['light', 'dark'])('%s', (theme) => {
    const color = tokens(style, theme);
    it.each([
      ['text', 'window', 4.5],
      ['text', 'page', 4.5],
      ['text', 'surface', 4.5],
      ['text', 'control', 4.5],
      ['text-quiet', 'page', 4.5],
      ['text-quiet', 'surface', 4.5],
      ['text', 'good-surface', 4.5],
      ['text', 'warning-surface', 4.5],
      ['text', 'bad-surface', 4.5],
      ['bad', 'page', 4.5],
      ['good', 'good-surface', 3],
      ['warning', 'warning-surface', 3],
      ['field-edge', 'surface', 3],
      ['on-accent', 'accent', 3],
    ] as const)('%s on %s', (front, back, least) => {
      expect(contrast(color.get(front)!, color.get(back)!)).toBeGreaterThanOrEqual(least);
    });
  });
});
