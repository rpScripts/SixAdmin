import { useState } from "react";
import { t } from "./language";
import type { Panel, Snapshot } from "./model";
import { PlayerActions } from "./management";
import "./field.css";

function CompanionHint({ s }: { s: Snapshot }) {
	const resource = s.resources.find((r) => r.name === "sixadmin");
	if (resource?.version === "1.0")
		return (
			<p className="warn">
				{t(
					"Upgrade the SixAdmin companion to 1.1 for positions, reports and life events.",
				)}
			</p>
		);
	if (!resource?.running)
		return (
			<p>
				{t(
					"Start the SixAdmin companion for live positions, reports and life events.",
				)}
			</p>
		);
	return null;
}

export function LiveMap(panel: Panel) {
	const { s } = panel;
	const [zone, setZone] = useState(0);
	const [selected, select] = useState("");
	const positions = new Map(s.positions?.map((p) => [p.id, p]));
	const located = s.players.flatMap((player) => {
		const p = positions.get(player.id);
		return p && p.key === player.key
			? [{ ...p, player, token: `${p.id}:${p.key}` }]
			: [];
	});
	const zones = [...new Set(located.map((p) => p.zone))].sort((a, b) => a - b);
	const current = zones.includes(zone) ? zone : zones[0];
	const points = located.filter((p) => p.zone === current);
	const active = points.find((p) => p.token === selected);
	const xs = points.map((p) => p.x),
		ys = points.map((p) => p.y);
	const left = Math.min(...xs),
		right = Math.max(...xs),
		bottom = Math.min(...ys),
		top = Math.max(...ys);
	const step = Math.ceil(Math.max(80, right - left, top - bottom) / 80) * 10;
	const percent = (offset: number) => `${50 + (offset * 10) / step}%`;
	return (
		<section className="card list">
			<div className="bar actions">
				<h2>
					{t("Live map")}{" "}
					<small>
						{located.length} / {s.players.length} {t("located")}
					</small>
				</h2>
				{!!zones.length && (
					<select
						aria-label="Zone"
						value={current}
						onChange={(e) => {
							setZone(Number(e.target.value));
							select("");
						}}
					>
						{zones.map((z) => (
							<option key={z} value={z}>
								Zone {z}
							</option>
						))}
					</select>
				)}
			</div>
			<CompanionHint s={s} />
			{!points.length ? (
				<p>
					{s.players.length
						? t("Waiting for player positions.")
						: t("No players connected.")}
				</p>
			) : (
				<div className="field-layout">
					<div className="field-map">
						<small>↑ +Y</small>
						<small>
							{step} m / {t("cell")} · +X →
						</small>
						{points.map((p) => (
							<button
								type="button"
								className="field-pin"
								key={p.token}
								title={p.player.name}
								aria-label={`#${p.id} ${p.player.name}`}
								aria-pressed={p === active}
								onClick={() => select(p.token)}
								style={{
									left: percent(p.x - (left + right) / 2),
									top: percent((top + bottom) / 2 - p.y),
								}}
							>
								{p.id}
							</button>
						))}
					</div>
					<div className="field-info">
						{active ? (
							<>
								<h2>
									#{active.id} {active.player.name}
								</h2>
								<PlayerActions {...panel} player={active.player} />
							</>
						) : (
							<p>{t("Select a player on the map or in the list.")}</p>
						)}
						<div className="field-list">
							{points.map((p) => (
								<button
									key={p.token}
									type="button"
									aria-pressed={p === active}
									onClick={() => select(p.token)}
								>
									#{p.id} {p.player.name}
									<small>
										X {Math.round(p.x)} · Y {Math.round(p.y)} · Z{" "}
										{Math.round(p.z)}
									</small>
								</button>
							))}
						</div>
					</div>
				</div>
			)}
		</section>
	);
}

type Ticket = NonNullable<Snapshot["reports"]>[number];

function Report({ report: r, s, ask, send }: Panel & { report: Ticket }) {
	const canManage = r.owner === s.username || s.role === "operator";
	const act = (value: string) => send("report", value, String(r.id));
	return (
		<article className="field-report">
			<div className="bar actions">
				<b>
					#{r.id} · {r.name}{" "}
					<small>
						{r.key} · {new Date(r.at * 1000).toLocaleString()}
					</small>
				</b>
				<small>{r.owner || t("Unassigned")}</small>
			</div>
			<div>{r.text}</div>
			<div className="actions">
				{r.closed ? (
					<button type="button" onClick={() => act("reopen")}>
						{t("Reopen")}
					</button>
				) : (
					<>
						{!r.owner ? (
							<button
								type="button"
								className="primary"
								onClick={() => act("claim")}
							>
								{t("Assign to me")}
							</button>
						) : (
							canManage && (
								<button type="button" onClick={() => act("release")}>
									{t("Unassign")}
								</button>
							)
						)}
						<button
							type="button"
							onClick={async () => {
								const note = await ask({
									title: `${t("Reports")} · #${r.id}`,
									description: t("Only visible to the moderation team."),
									action: t("Save note"),
									field: t("Internal note"),
									limit: 240,
								});
								if (note?.trim()) await act(`note ${note.trim()}`);
							}}
						>
							{t("Add note")}
						</button>
						{canManage && (
							<button type="button" onClick={() => act("close")}>
								{t("Close report")}
							</button>
						)}
					</>
				)}
			</div>
			{!!r.events.length && (
				<details>
					<summary>
						{t("History")} ·{" "}
						{r.events.length === 25 ? t("Latest 25") : r.events.length}
					</summary>
					{r.events.map(([at, actor, event], index) => (
						<div className="record" key={[at, actor, event, index].join(":")}>
							<time>{new Date(at * 1000).toLocaleString()}</time>
							<b>{actor}</b>
							<span>
								{event.startsWith("note ")
									? `${t("Internal note")} · ${event.slice(5)}`
									: t(event)}
							</span>
						</div>
					))}
				</details>
			)}
		</article>
	);
}

export function Reports(panel: Panel) {
	const [closed, setClosed] = useState(false);
	const reports = panel.s.reports ?? [];
	const filtered = reports.filter((r) => r.closed === closed);
	return (
		<section className="card list">
			<div className="bar actions">
				<h2>{t("Reports")}</h2>
				<div className="actions">
					{[false, true].map((value) => (
						<button
							type="button"
							key={String(value)}
							aria-pressed={closed === value}
							className={closed === value ? "primary" : ""}
							onClick={() => setClosed(value)}
						>
							{t(value ? "Closed" : "Open")} ·{" "}
							{reports.filter((r) => r.closed === value).length}
						</button>
					))}
				</div>
			</div>
			<CompanionHint s={panel.s} />
			{filtered.length === (closed ? 50 : 100) && (
				<p>
					{t(
						closed
							? "Showing the latest 50 closed reports."
							: "Showing the oldest 100 open reports.",
					)}
				</p>
			)}
			{!filtered.length && (
				<p>
					{closed
						? t("No closed reports.")
						: t(
								"Players can send a report in chat with /report followed by a message.",
							)}
				</p>
			)}
			{filtered.map((r) => (
				<Report {...panel} key={r.id} report={r} />
			))}
		</section>
	);
}
