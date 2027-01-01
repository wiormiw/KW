export type Theme = 'system' | 'light' | 'dark';

/** Kept by the web view, not in the notes: each device has its own, and it is known before the first paint. */
export function theme(): Theme {
	const t = localStorage.getItem('theme');
	return t === 'light' || t === 'dark' ? t : 'system';
}

export function applyTheme(t: Theme = theme()) {
	localStorage.setItem('theme', t);
	if (t === 'system') delete document.documentElement.dataset.theme;
	else document.documentElement.dataset.theme = t;
}
