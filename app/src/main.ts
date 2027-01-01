import '@fontsource-variable/figtree/wght.css';
import '@fontsource-variable/fredoka/wght.css';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { startLook } from './lib/theme';

startLook();
mount(App, { target: document.getElementById('app')! });
