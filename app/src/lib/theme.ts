export type Theme = 'system' | 'light' | 'dark';

/** MainActivity.kt has the other side. It is only there on Android. */
type Android = { bars(): string; drawn(): void; dark(dark: boolean): void };
const android = (window as { KwAndroid?: Android }).KwAndroid;
const systemDark = matchMedia('(prefers-color-scheme: dark)');

/** Kept by the web view, not in the notes: each device has its own, and it is known before the first paint. */
export function theme(): Theme {
	const t = localStorage.getItem('theme');
	return t === 'light' || t === 'dark' ? t : 'system';
}

const isDark = (t: Theme) => t === 'dark' || (t === 'system' && systemDark.matches);

export function applyTheme(t: Theme = theme()) {
	localStorage.setItem('theme', t);
	if (t === 'system') delete document.documentElement.dataset.theme;
	else document.documentElement.dataset.theme = t;
	android?.dark(isDark(t));
}

/** Before the first paint: the theme, and on Android the space that the system bars need. */
export function startLook() {
	applyTheme();
	systemDark.addEventListener('change', () => applyTheme());
	if (!android) return;
	const bars = () => {
		const [top, bottom] = android.bars().split(' ');
		document.documentElement.style.setProperty('--top', `${top}px`);
		document.documentElement.style.setProperty('--bottom', `${bottom}px`);
	};
	(window as { kwBars?: () => void }).kwBars = bars;
	bars();
}

/** The first notes are in the page, so the splash can go. */
export const drawn = () => android?.drawn();
