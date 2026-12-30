import js from '@eslint/js';
import globals from 'globals';

export default [
  {
    files: ['ui/**/*.js', 'scripts/**/*.mjs', 'tests/**/*.mjs'],
    rules: js.configs.recommended.rules,
  },
  {
    files: ['ui/**/*.js'],
    languageOptions: { sourceType: 'script', globals: globals.browser },
  },
  {
    files: ['ui/main.js','ui/hud.js'],
    languageOptions: { globals: { t: 'readonly', setLocale: 'readonly' } },
  },
  {
    files: ['ui/main.js','ui/hud.js'],
    languageOptions: { globals: { icons: 'readonly', icon: 'readonly' } },
  },
  {
    files: ['scripts/**/*.mjs', 'tests/**/*.mjs'],
    languageOptions: { globals: globals.node },
  },
  {
    files: ['tests/ui.mjs'],
    languageOptions: { globals: { ...globals.browser, calls: 'readonly', fire: 'readonly', seed: 'readonly', saved: 'readonly' } },
  },
];
