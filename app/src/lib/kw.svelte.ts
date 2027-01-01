import { api, type Count, type Filter, type Label, type Overview, type Row } from './api';
import { t, told } from './i18n.svelte';
import { localDay } from './words';

export type Place = 'notes' | 'ask' | 'labels' | 'settings' | 'trash';
/** `label`: an id, `none`, or nothing for all notes. `note`: an id, or `new`. */
export type Route = { place: Place; label?: string; note?: string };
type Toast = { text: string; action?: string; run?: () => void; bad?: boolean };

const PAGE = 60;

function read(): Route {
	const [place, label, note] = location.hash.slice(2).split('/');
	const known = ['notes', 'ask', 'labels', 'settings', 'trash'].includes(place);
	return { place: known ? (place as Place) : 'notes', label: label || undefined, note: note || undefined };
}
const write = (r: Route) => `#/${r.place}/${r.label ?? ''}/${r.note ?? ''}`;

class Kw {
	route = $state<Route>(read());
	/** Changes when the editor must start again with another note. */
	editor = $state(0);
	labels = $state<Label[]>([]);
	counts = $state<Count[]>([]);
	peers = $state<Overview['peers']>([]);
	provider = $state<Overview['provider']>(null);
	phone = $state(false);
	garden = $state<Overview['garden']>({ week: [], streak: 0, total: 0 });
	rows = $state<Row[]>([]);
	query = $state('');
	loaded = $state(false);
	more = $state(false);
	error = $state('');
	today = $state(localDay());
	toast = $state<Toast | null>(null);
	syncing = $state(false);
	syncError = $state('');

	/** The open editor sets these, so the app can save before it closes and refresh after a sync. */
	flush: () => Promise<boolean> = async () => true;
	refreshEditor: () => void = () => {};

	#toastTimer: ReturnType<typeof setTimeout> | undefined;
	#syncTimer: ReturnType<typeof setTimeout> | undefined;
	#ask = 0;

	label = (id: string | null | undefined) => this.labels.find((l) => l.id === id);
	total = $derived(this.counts.reduce((n, c) => n + c.total, 0));
	count = (id: string | null) => this.counts.find((c) => c.label_id === id);

	start() {
		addEventListener('popstate', () => this.#moved());
		setInterval(() => {
			if (this.today === localDay()) return;
			this.today = localDay();
			void this.reload();
		}, 30_000);
		const first = this.reload();
		void first.then(() => this.syncSoon(0));
		return first;
	}

	#moved() {
		const old = this.route;
		this.route = read();
		if (old.note !== this.route.note) this.editor++;
		if (old.place !== this.route.place || old.label !== this.route.label) {
			this.query = '';
			void this.load();
		}
	}

	go(r: Route, replace = false) {
		if (write(r) === write(this.route)) return;
		history[replace ? 'replaceState' : 'pushState'](null, '', write(r));
		this.#moved();
	}

	/** A new note got its id. The editor stays as it is. */
	named(id: string) {
		this.route = { ...this.route, note: id };
		history.replaceState(null, '', write(this.route));
	}

	open(note: string) {
		// On a wide screen the list stays visible, so each note must not become a step for the back button.
		this.go({ ...this.route, place: this.route.place === 'trash' ? 'trash' : 'notes', note }, !!this.route.note);
	}

	close() {
		if (this.route.note) this.go({ ...this.route, note: undefined }, true);
	}

	compose() {
		if (this.route.place !== 'notes') this.go({ place: 'notes' });
		if (this.route.note === 'new') this.editor++;
		else this.open('new');
	}

	#filter(): Filter {
		const { place, label } = this.route;
		if (place === 'trash') return { view: 'trash', query: this.query };
		return { query: this.query, label_id: label && label !== 'none' ? label : undefined, unlabeled: label === 'none' };
	}

	async load(more = false) {
		if (this.route.place !== 'notes' && this.route.place !== 'trash') return;
		const mine = ++this.#ask;
		const offset = more ? this.rows.length : 0;
		// A refresh keeps as many rows as are on the screen, so the list does not jump.
		const limit = more || !this.loaded ? PAGE : Math.max(PAGE, Math.min(this.rows.length, 600));
		try {
			const rows = await api.list({ ...this.#filter(), limit, offset });
			// An answer for an older search must not replace a newer one.
			if (mine !== this.#ask) return;
			const have = new Set(more ? this.rows.map((r) => r.id) : []);
			this.rows = more ? [...this.rows, ...rows.filter((r) => !have.has(r.id))] : rows;
			this.more = rows.length === limit;
			this.error = '';
		} catch (e) {
			if (mine === this.#ask) this.error = told(e);
		}
		this.loaded = true;
	}

	async reload() {
		try {
			const o = await api.overview(this.today);
			this.garden = o.garden;
			[this.labels, this.counts, this.peers, this.provider, this.phone] = [o.labels, o.counts, o.peers, o.provider, o.phone];
		} catch (e) {
			[this.error, this.loaded] = [told(e), true];
			return;
		}
		await this.load();
	}

	/** Something in the notes changed here. */
	changed() {
		void this.reload();
		this.syncSoon(4000);
	}

	say(text: string, more: Omit<Toast, 'text'> = {}) {
		clearTimeout(this.#toastTimer);
		this.toast = { text, ...more };
		this.#toastTimer = setTimeout(() => (this.toast = null), more.run ? 8000 : 5000);
	}

	/** Runs something and shows the error if there is one. */
	async attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
		try {
			return await work();
		} catch (e) {
			this.say(told(e), { bad: true });
		}
	}

	async tick(id: string, done: boolean) {
		const row = this.rows.find((r) => r.id === id);
		if (row) row.done = done;
		await this.flush();
		await this.attempt(() => api.patch(id, { done }));
		this.refreshEditor();
		// The flower opens first, then the row moves to its new place.
		setTimeout(() => this.changed(), 420);
	}

	async trash(id: string) {
		const ok = await this.attempt(() => api.setDeleted(id, true));
		if (!ok) return;
		if (this.route.note === id) this.close();
		this.changed();
		this.say(t('Moved to trash'), { action: t('Undo'), run: () => void this.restore(id) });
	}

	async restore(id: string) {
		if (await this.attempt(() => api.setDeleted(id, false))) this.changed();
	}

	get target() {
		return this.peers.find((p) => p.target);
	}

	syncSoon(wait: number) {
		if (!this.target) return;
		clearTimeout(this.#syncTimer);
		this.#syncTimer = setTimeout(() => void this.sync(false), wait);
	}

	/** Without `loud`, a PC that is off is normal and not an error on the screen. */
	async sync(loud: boolean) {
		if (this.syncing) return;
		this.syncing = true;
		try {
			await this.flush();
			const r = await api.sync(this.phone ? 'Phone' : 'PC');
			this.syncError = '';
			if (r?.received) {
				await this.reload();
				this.refreshEditor();
			}
			if (loud && r) this.say(r.received + r.sent ? t('{received} received, {sent} sent', { received: r.received, sent: r.sent }) : t('Everything is up to date'));
			this.peers = (await api.overview(this.today)).peers;
		} catch (e) {
			this.syncError = told(e);
			if (loud) this.say(this.syncError, { bad: true });
		}
		this.syncing = false;
	}
}

export const kw = new Kw();
