import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	plugins: [svelte()],
	// `tauri android dev` gives the address at which the phone finds this PC.
	server: { port: 1430, strictPort: true, host: process.env.TAURI_DEV_HOST || 'localhost' },
	// No files inside the CSS: the CSP of the app blocks `data:` fonts.
	build: { target: 'es2022', assetsInlineLimit: 0 },
	test: { include: ['tests/*.test.ts'] }
});
