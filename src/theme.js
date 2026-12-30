// Light or dark: as Windows has it, until the user picks one with the button.
const system = matchMedia('(prefers-color-scheme: dark)');
const root = document.documentElement;
if (['light', 'dark'].includes(localStorage.theme)) root.dataset.theme = localStorage.theme;

export const isDark = () => (root.dataset.theme ?? (system.matches ? 'dark' : 'light')) === 'dark';

function atOnce() {
  root.classList.add('theme-switching');
  requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove('theme-switching')));
}

// The window fades from one theme to the other as one picture. Fading every colour instead is jerky.
let fading;
export function flip(then) {
  const change = () => {
    atOnce();
    localStorage.theme = root.dataset.theme = isDark() ? 'light' : 'dark';
    return then();
  };
  if (!document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) return change();
  const mine = (fading = document.startViewTransition(change));
  mine.ready.catch(() => {}); // another fade took over
  mine.finished.finally(() => { if (fading === mine) fading = null; });
}
// The picture covers the buttons, so a click ends the fade and goes to the button under it.
addEventListener('click', async (e) => {
  if (!fading || e.target !== root) return;
  fading.skipTransition();
  await fading.finished;
  document.elementFromPoint(e.clientX, e.clientY)?.closest('button')?.click();
});
export const onSystemChange = (then) => system.addEventListener('change', () => (atOnce(), then()));
