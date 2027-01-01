import '@fontsource-variable/figtree/wght.css';
import '@fontsource-variable/fredoka/wght.css';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { startLang } from './lib/i18n.svelte';
import { startLook } from './lib/theme';

startLook();
startLang();
mount(App, { target: document.getElementById('app')! });
