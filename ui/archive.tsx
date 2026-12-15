import { t } from "./language";
import { useEffect, useState } from "react";
import { type Panel, type Snapshot, duration } from "./model";
type Entry = [number, number, string, string, string | number];
export function useArchive<T>(
	kind: string,
	q = "",
	key = "",
	offset = 0,
	refresh = 0,
) {
	const [rows, set] = useState<T[]>([]);
	const [error, warn] = useState("");
	useEffect(() => {
		if (kind === "skip") return;
		const controller = new AbortController();
		const timer = setTimeout(async () => {
			try {
				const params = new URLSearchParams({
					kind,
					q,
					key,
					offset: String(offset),
					refresh: String(refresh),
				});
				const res = await fetch(`/api/archive?${params}`, {
					signal: controller.signal,
				});
				if (!res.ok) throw Error("Archive unavailable");
				const data = await res.json();
				if (!controller.signal.aborted) {
					set(data);
					warn("");
				}
			} catch {
				if (!controller.signal.aborted) {
					set([]);
					warn("Could not load archive.");
				}
			}
		}, 180);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	}, [kind, q, key, offset, refresh]);
	return { rows, error };
}
export function Archive({
	subject = "",
	onClose,
}: {
	subject?: string;
	onClose?: () => void;
}) {
	const [kind, select] = useState(subject ? "timeline" : "");
	const [offset, page] = useState(0);
	const [q, filter] = useState("");
	const [refresh, bump] = useState(0);
	const { rows, error } = useArchive<Entry>(kind, q, subject, offset, refresh);
	return (
		<section className="card list">
			<h2>
				{subject ? `${t("Player activity")} · ${subject}` : t("Log archive")}
			</h2>
			<div className="actions">
				<select
					aria-label="Record type"
					value={kind}
					onChange={(e) => {
						select(e.target.value);
						filter("");
						page(0);
					}}
				>
					{(subject
						? [
								"timeline",
								"sessions",
								"warn",
								"join",
								"leave",
								"death",
								"respawn",
								"report",
								"kick",
								"ban",
							]
						: ["", "command", "console", "chat", "warn", "join", "leave"]
					).map((v) => (
						<option key={v} value={v}>
							{t(v || "All events")}
						</option>
					))}
				</select>
				{kind !== "sessions" && (
					<input
						aria-label="Search archive"
						placeholder={t("Search archive…")}
						maxLength={150}
						value={q}
						onChange={(e) => {
							filter(e.target.value);
							page(0);
						}}
					/>
				)}
				<button type="button" onClick={() => bump(refresh + 1)}>
					{t("Refresh")}
				</button>
				{onClose && (
					<button type="button" onClick={onClose}>
						{t("Close")}
					</button>
				)}
			</div>
			{error && <p role="alert">{error}</p>}
			{!rows.length && <p>{t("No records found.")}</p>}
			{rows.map(([id, at, label, key, value]) => (
				<div
					key={id}
					className={kind === "timeline" ? "record field-event" : "record"}
				>
					<time>{new Date(at * 1000).toLocaleString()}</time>
					<b>
						{kind === "timeline" ? t(label) : label} {!subject && key}
					</b>
					<span>
						{typeof value === "number"
							? duration(value - at) +
								" · last seen " +
								new Date(value * 1000).toLocaleString()
							: value}
					</span>
				</div>
			))}
			<Pager count={rows.length} offset={offset} page={page} />
		</section>
	);
}
function Pager({
	count,
	offset,
	page,
}: {
	count: number;
	offset: number;
	page: (n: number) => void;
}) {
	return (
		(offset > 0 || count === 100) && (
			<div className="actions">
				<button
					type="button"
					disabled={!offset}
					onClick={() => page(offset - 100)}
				>
					{t("Previous")}
				</button>
				Page {1 + offset / 100}
				<button
					type="button"
					disabled={count < 100}
					onClick={() => page(offset + 100)}
				>
					{t("Next")}
				</button>
			</div>
		)
	);
}
export function Profiles({ s, ask, send }: Panel) {
	const [query, filter] = useState("");
	const [offset, page] = useState(0);
	const [subject, open] = useState("");
	const [refresh, bump] = useState(0);
	const recent = !query && !offset;
	const { rows, error } = useArchive<Snapshot["history"][number]>(
		recent ? "skip" : "profiles",
		query,
		"",
		offset,
		refresh,
	);
	const list = recent ? s.history.slice(0, 100) : rows;
	return subject ? (
		<Archive subject={subject} onClose={() => open("")} />
	) : (
		<section className="card list">
			<h2>{t("Player history")}</h2>
			<p>
				{t(
					"Playtime and sessions are sampled by short key. Keys can change or collide.",
				)}
			</p>
			<input
				aria-label="Search history"
				value={query}
				onChange={(e) => {
					filter(e.target.value);
					page(0);
				}}
				placeholder={t("Search all names or short keys…")}
			/>
			{!recent && error && <p role="alert">{error}</p>}
			{list.map((p) => (
				<div className="row" key={p.key}>
					<div>
						<b>{p.name}</b>
						<small>
							{p.key} · {duration(p.seconds)} ·{" "}
							{new Date(p.last * 1000).toLocaleString()}
						</small>
						{p.note && <p>{p.note}</p>}
					</div>
					<div className="actions">
						<button type="button" onClick={() => open(p.key)}>
							{t("Timeline")}
						</button>
						<button
							type="button"
							onClick={async () => {
								const note = await ask({
									title: p.name,
									description:
										"Only operators can see notes. Clear the field to remove the note.",
									field: t("Player note"),
									initial: p.note,
									limit: 500,
									action: t("Save note"),
								});
								if (note !== null && (await send("note", note, p.key)))
									bump(refresh + 1);
							}}
						>
							{p.note ? t("Edit note") : t("Add note")}
						</button>
					</div>
				</div>
			))}
			<Pager count={list.length} offset={offset} page={page} />
		</section>
	);
}
