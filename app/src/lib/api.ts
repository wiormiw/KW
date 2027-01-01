import { Channel, invoke } from '@tauri-apps/api/core';
import type { Fields } from './saver';

export type Label = { id: string; name: string; description: string; words: string; color: string; checkable: boolean; position: number };
export type Row = { id: string; title: string; excerpt: string; label_id: string | null; due: string | null; done: boolean; pinned: boolean; updated_at: number };
export type Note = { id: string; title: string; body: string; rich: string; label_id: string | null; due: string | null; done: boolean; pinned: boolean; deleted: boolean; created_at: number; updated_at: number };
export type Count = { label_id: string | null; total: number; open: number };
export type Peer = { id: string; name: string; last_sync: number | null; target: boolean };
export type Provider = { url: string; model: string };
export type Garden = { week: { day: string; wrote: boolean; flowers: number }[]; streak: number; total: number };
export type Overview = { garden: Garden; labels: Label[]; counts: Count[]; provider: Provider | null; peers: Peer[]; phone: boolean };
export type Filter = { view?: 'active' | 'open' | 'trash'; label_id?: string; unlabeled?: boolean; query?: string; limit?: number; offset?: number };
export type Answer = { found: 'match' | 'wholelabel' | 'nothing'; label: string | null; when: string | null; notes: Note[] };
export type Conflict = { id: string; title: string; mine: string; theirs: string; mine_title: string; theirs_title: string };
export type Plan = { new: number; updated: number; unchanged: number; older: number; in_trash: number; deleted: number; conflicts: Conflict[]; new_labels: string[]; problems: string[] };
export type Choice = 'mine' | 'theirs' | 'both';

export const api = {
	startArgs: () => invoke<string[]>('start_args'),
	overview: (today: string) => invoke<Overview>('overview', { today }),
	list: (filter: Filter) => invoke<Row[]>('list_notes', { filter }),
	note: (id: string) => invoke<Note | null>('get_note', { id }),
	create: (f: Fields) => invoke<Note>('create_note', { draft: { title: f.title, body: f.body, rich: f.rich, label_id: f.label_id || null, due: f.due || null } }),
	patch: (id: string, patch: Record<string, unknown>) => invoke<Note>('patch_note', { id, patch }),
	setDeleted: (id: string, deleted: boolean) => invoke<Note>('set_deleted', { id, deleted }),
	emptyTrash: () => invoke<void>('empty_trash'),
	saveLabel: (l: { id: string | null; name: string; description: string; words: string; color: string; checkable: boolean }) => invoke<Label>('save_label', l),
	orderLabels: (ids: string[]) => invoke<void>('order_labels', { ids }),
	deleteLabel: (id: string, moveTo: string | null) => invoke<void>('delete_label', { id, moveTo }),
	ask: (question: string, today: string) => invoke<Answer>('ask_notes', { question, today }),
	askProvider: (question: string, today: string, onText: (t: string) => void) => {
		const ch = new Channel<string>();
		ch.onmessage = onText;
		return invoke<number>('ask_provider', { question, today, onText: ch });
	},
	/** Resolves to false when the provider stopped before the end. */
	write: (request: string, today: string, onText: (t: string) => void) => {
		const ch = new Channel<string>();
		ch.onmessage = onText;
		return invoke<boolean>('write_note', { request, today, onText: ch });
	},
	stopAnswer: () => invoke<void>('stop_answer'),
	saveProvider: (url: string, model: string, key: string | null) => invoke<boolean>('save_provider', { url, model, key }),
	hasKey: () => invoke<boolean>('has_key'),
	exportExcel: (labels: string[] | null, today: string) => invoke<boolean>('export_excel', { labels, today }),
	readExcel: () => invoke<Plan | null>('read_excel'),
	applyExcel: (choices: Record<string, Choice>, restore: boolean) => invoke<void>('apply_excel', { choices, restore }),
	invite: () => invoke<{ link: string; svg: string; address: string }>('invite'),
	pair: (link: string) => invoke<void>('pair', { link }),
	forget: (id: string) => invoke<void>('forget', { id }),
	sync: (device: string) => invoke<{ received: number; sent: number } | null>('sync_now', { device })
};
