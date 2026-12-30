// Light or dark: as Windows has it, until the user picks one with the button.
const system = matchMedia('(prefers-color-scheme: dark)');
const root = document.documentElement;
if (['light', 'dark'].includes(localStorage.theme)) root.dataset.theme = localStorage.theme;

export const isDark = () => (root.dataset.theme ?? (system.matches ? 'dark' : 'light')) === 'dark';

function atOnce() {
  root.classList.add('theme-switching');
  requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove('theme-switching')));
}
export function flip() {
  atOnce();
  localStorage.theme = root.dataset.theme = isDark() ? 'light' : 'dark';
}
export const onSystemChange = (then) => system.addEventListener('change', () => (atOnce(), then()));
