/** A formatted text is in `rich` and leaves `body` empty. A plain text is in `body`. */
export type Fields = { title: string; body: string; rich: string; label_id: string; due: string; done: boolean; pinned: boolean };
export type SaveState = 'saved' | 'waiting' | 'failed';

type Backend = {
	create(f: Fields): Promise<string>;
	patch(id: string, p: Record<string, unknown>): Promise<unknown>;
};

const PAUSE = 400;

/** Saves one open note by itself. One save at a time; what is typed during a save goes into the next one. */
export class Saver {
	fields: Fields;
	#saved: Fields;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#running: Promise<void> | undefined;

	constructor(
		private backend: Backend,
		public id: string | null,
		start: Fields,
		private tell: (s: SaveState, error?: string) => void
	) {
		this.fields = { ...start };
		this.#saved = { ...start };
	}

	get dirty() {
		return Object.keys(this.#changes()).length > 0;
	}

	get blank() {
		return !this.fields.title.trim() && !this.fields.body.trim() && !this.fields.rich;
	}

	change(part: Partial<Fields>) {
		Object.assign(this.fields, part);
		clearTimeout(this.#timer);
		if (!this.dirty) return this.tell('saved');
		this.tell('waiting');
		this.#timer = setTimeout(() => void this.flush(), PAUSE);
	}

	/** Takes a version from outside. Returns false when the user has text that is not saved yet. */
	refresh(f: Fields) {
		if (this.dirty || this.#running) return false;
		this.fields = { ...f };
		this.#saved = { ...f };
		return true;
	}

	/** Saves now, and waits until nothing is left to save. */
	async flush(): Promise<void> {
		clearTimeout(this.#timer);
		while (this.#running) await this.#running;
		if (!this.dirty || (this.id === null && this.blank)) return;
		let failed = false;
		this.#running = this.#save().catch((e) => {
			failed = true;
			this.tell('failed', String(e));
		});
		await this.#running;
		this.#running = undefined;
		if (!failed) await this.flush();
	}

	#changes(): Partial<Fields> {
		return Object.fromEntries(Object.entries(this.fields).filter(([k, v]) => this.#saved[k as keyof Fields] !== v));
	}

	async #save() {
		const now = { ...this.fields };
		if (this.id === null) {
			this.id = await this.backend.create(now);
			// The backend makes new notes without these two, so they go into the next save.
			this.#saved = { ...now, done: false, pinned: false };
		} else {
			const p: Record<string, unknown> = this.#changes();
			if ('title' in p) p.seen_title = this.#saved.title;
			// Both belong together: one alone could say that the format is gone.
			if ('body' in p || 'rich' in p) Object.assign(p, { body: now.body, rich: now.rich, seen_body: this.#saved.body, seen_rich: this.#saved.rich });
			await this.backend.patch(this.id, p);
			this.#saved = now;
		}
		if (!this.dirty) this.tell('saved');
	}
}
