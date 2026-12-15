import type { Settings, Community } from "./server";
import type { Ask } from "./dialog";
export type Player = { name: string; id: number; key: string };
export type Theme = {
	accent: string;
	font: "inter" | "system" | "mono" | "serif";
	size: number;
};
export type Snapshot = {
	positions?: {
		id: number;
		key: string;
		x: number;
		y: number;
		z: number;
		zone: number;
	}[];
	reports?: {
		id: number;
		at: number;
		key: string;
		name: string;
		text: string;
		owner: string;
		closed: boolean;
		events: [number, string, string][];
	}[];
	build: number | null;
	queued: boolean;
	inventory?: Record<string, boolean | null>;
	admins: string[];
	durations: Record<number, number>;
	chat: [number, string][];
	update_log: [number, string][];
	plan: { notify: boolean; empty: boolean; days: number[]; time: string };
	release: {
		checked: number;
		error: boolean;
		checking: boolean;
		package: boolean;
		latest: number | null;
	};
	settings: Settings | null;
	community: Community;
	unconfirmed: boolean;
	companion: boolean;
	auto_update: boolean;
	watchdog: boolean;
	cleanup: boolean;
	updating: boolean;
	scopes?: string[];
	team: Record<string, string>;
	temporary: string[];
	grants: Record<string, string[]>;
	fingerprint: string | null;
	invite: string | null;
	host: {
		cpu: number;
		ram: number;
		total: number;
		disk: [number, number] | null;
		load: number;
	};
	appearance: Theme;
	backup_time: string | null;
	backup_next: number | null;
	backup_keep: number;
	name: string;
	status: string;
	slots: number | null;
	address: string;
	memory: number;
	cpu: number;
	uptime: number;
	restart: number | null;
	players: Player[];
	history: {
		name: string;
		key: string;
		last: number;
		seconds: number;
		note: string;
	}[];
	resources: {
		name: string;
		version: string;
		running: boolean;
		kib: number | null;
	}[];
	logs: [number, string][];
	activity: [number, number, number, number][];
	role: "operator" | "moderator" | "viewer";
	username: string;
	online?: number;
	daily: string | null;
	next: number | null;
	native_players: boolean;
	native_resources: boolean;
	backups: {
		id: string;
		at: number;
		bytes: number;
		files: number;
		safety: boolean;
		automatic: boolean;
	}[];
	audit: [number, number, string, string, string][];
};
export type Send = (
	kind: string,
	value?: string,
	key?: string,
) => Promise<boolean>;
export type Panel = { s: Snapshot; send: Send; ask: Ask };
export const duration = (n: number) =>
	n < 60
		? `${Math.floor(n)}s`
		: n < 3600
			? `${Math.floor(n / 60)}m ${n % 60}s`
			: `${Math.floor(n / 3600)}h ${Math.floor(n / 60) % 60}m`;
export async function post(url: string, data: unknown) {
	const r = await fetch(url, {
		method: "POST",
		headers: { "Content-Type": "application/json", "X-SixAdmin": "1" },
		body: JSON.stringify(data),
	});
	if (!r.ok)
		throw Error(
			r.status === 401
				? "Check your password or sign in again."
				: r.status === 429
					? "Wait one second before retrying."
					: (await r.text()) || "Service unavailable.",
		);
}
