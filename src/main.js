import '@fontsource-variable/geist';
import '@fontsource-variable/geist-mono';
import './calm.css';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';

matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
  const { classList } = document.documentElement;
  classList.add('theme-switching');
  requestAnimationFrame(() => requestAnimationFrame(() => classList.remove('theme-switching')));
});

mount(App, { target: document.getElementById('app') });
