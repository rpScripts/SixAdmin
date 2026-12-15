import { t } from "./language";
import { Profiles } from "./archive";
import { useState } from "react";
import { duration, type Panel, type Player } from "./model";
import { Console } from "./dashboard";
export function Players({ s, send, ask }: Panel) {
	const notices = s.resources.some((r) => r.name === "sixadmin" && r.running);
	async function extra(p: Player, kind: string, label: string) {
		const notice = kind === "warn" || kind === "message";
		const value = await ask({
			title: `${t(label)} · #${p.id} ${p.name}`,
			description: notice
				? kind === "warn"
					? "Send a private warning and record it on this profile."
					: "Send a private notice."
				: "Verify the player before changing in-game admin rights. SixM saves this change.",
			action: label,
			field: notice ? t("Message") : undefined,
			limit: 140,
			danger: !notice,
		});
		if (value !== null) await send(kind, value, `${p.id}:${p.key}`);
	}
	async function moderate(p: Player, verb: string) {
		const invite = verb === "whitelist add";
		const reason = await ask({
			title: `${p.name} · #${p.id}`,
			action: invite
				? t("Invite")
				: verb === "ban"
					? t("Ban player")
					: "Kick player",
			description: invite
				? "Add this player to the whitelist?"
				: verb === "ban"
					? "Disconnect this player and block their current key."
					: "Disconnect this player. They can rejoin.",
			field: invite ? undefined : "Reason (optional)",
			danger: !invite,
		});
		if (reason !== null)
			void send("command", `${verb} #${p.id} ${reason}`, p.key);
	}
	return (
		<>
			<section className="card list">
				<h2>Online · {s.players.length}</h2>
				{!s.players.length && <p>{t("No players connected.")}</p>}
				{s.players.map((p) => (
					<div className="row" key={p.key}>
						<div>
							<b>
								#{p.id}　{p.name}
							</b>
							<small>
								{p.key} · {duration(s.durations?.[p.id] ?? 0)}
							</small>
						</div>
						<div className="actions">
							{[
								...(notices
									? [
											["warn", "Warn"],
											["message", "Message"],
										]
									: []),
								...(s.role === "operator"
									? [
											["admin_add", "Grant admin"],
											["admin_remove", "Revoke admin"],
										]
									: []),
							].map(([kind, label]) => (
								<button
									type="button"
									key={kind}
									onClick={() => extra(p, kind, label)}
								>
									{t(label)}
								</button>
							))}
							{(s.role === "operator" || s.scopes?.includes("invite")
								? ["whitelist add", "kick", "ban"]
								: ["kick", "ban"]
							).map((v) => (
								<button
									type="button"
									className={v === "ban" ? "danger" : ""}
									key={v}
									onClick={() => moderate(p, v)}
								>
									{v === "whitelist add"
										? "Invite"
										: v === "kick"
											? "Kick"
											: "Ban"}
								</button>
							))}
						</div>
					</div>
				))}
			</section>
			{s.role === "operator" && <Profiles s={s} send={send} ask={ask} />}
		</>
	);
}
export function Resources({ s, send, ask }: Panel) {
	const resources = [
		...s.resources,
		...Object.keys(s.inventory ?? {})
			.filter((name) => !s.resources.some((r) => r.name === name))
			.map((name) => ({ name, version: "", running: false, kib: null })),
	];
	const [query, filter] = useState("");
	return (
		<section className="card list">
			<h2>
				{s.resources.filter((r) => r.running).length} of {resources.length}{" "}
				running
			</h2>
			<input
				aria-label="Find resource"
				value={query}
				onChange={(e) => filter(e.target.value)}
				placeholder={t("Find a resource…")}
			/>
			{resources
				.filter((r) => r.name.toLowerCase().includes(query.toLowerCase()))
				.map((r) => (
					<div className="row" key={r.name}>
						<div>
							<b>
								{r.name} {r.version}
							</b>
							<small className={r.running ? "good" : ""}>
								{r.running ? `Running · ${r.kib ?? "—"} KiB` : "Stopped"}
							</small>
						</div>
						<div className="actions">
							{s.inventory && typeof s.inventory[r.name] === "boolean" && (
								<label className="check">
									<input
										type="checkbox"
										checked={!!s.inventory[r.name]}
										onChange={async (e) => {
											const on = e.target.checked;
											if (
												(await ask({
													title: "Autostart · " + r.name,
													description: t(
														"Change resource.toml and apply immediately if running.",
													),
													action: t(on ? "Enable" : "Disable"),
													danger: !on,
												})) !== null
											)
												await send("autostart", on ? "on" : "off", r.name);
										}}
									/>
									Autostart
								</label>
							)}
							{s.status === "Running" &&
								s.resources.includes(r) &&
								(s.role === "operator" || s.scopes?.includes("resources")) &&
								(r.running ? ["Restart", "Stop"] : ["Start"]).map((v) => (
									<button
										type="button"
										key={v}
										onClick={async () => {
											if (
												v === "Start" ||
												(await ask({
													title: `${v} ${r.name}?`,
													description:
														"This may interrupt players using the resource.",
													action: v,
													danger: v === "Stop",
												})) !== null
											)
												void send("command", `${v.toLowerCase()} ${r.name}`);
										}}
									>
										{v}
									</button>
								))}
						</div>
					</div>
				))}
			{!resources.length && <p>Waiting for a resource report from SixM.</p>}
		</section>
	);
}
export function Moderation({ s, send, ask }: Panel) {
	const [message, set] = useState("");
	const command = (v: string) => send("command", v);
	return (
		<>
			<section className="card list">
				<h2>Server announcements</h2>
				<form
					onSubmit={async (e) => {
						e.preventDefault();
						if (await command(`announce ${message}`)) set("");
					}}
				>
					<input
						required
						maxLength={160}
						aria-label="Announcement"
						value={message}
						onChange={(e) => set(e.target.value)}
						placeholder="Message all online players…"
					/>
					<button type="submit">Announce</button>
				</form>
				<h2>Access control</h2>
				<p>
					Results appear below. Open Players to kick or ban a connected player.
				</p>
				<div className="actions">
					{Object.entries({
						"List bans": "bans",
						"List invitations": "whitelist",
						Refusals: "whitelist refused",
						"Enable whitelist": "whitelist on",
						"Open server": "whitelist off",
					})
						.filter(([, v]) => s.role === "operator" || v === "bans")
						.map(([label, v]) => (
							<button
								type="button"
								key={v}
								onClick={async () => {
									if (
										(v === "whitelist on" || v === "whitelist off") &&
										(await ask({
											title: label,
											description:
												v === "whitelist on"
													? "Invite everyone currently connected and enable the whitelist?"
													: "Disable the whitelist? Anyone can join.",
											action: label,
											danger: true,
										})) === null
									)
										return;
									void command(v);
								}}
							>
								{t(label)}
							</button>
						))}
					{(s.role === "operator"
						? ["Unban", "Remove invitation"]
						: ["Unban"]
					).map((v) => (
						<button
							type="button"
							key={v}
							onClick={async () => {
								const n = await ask({
									title: v,
									description:
										"Enter the record number from the list, which differs from the player ID.",
									field: "Record number",
									number: true,
									action: v,
									danger: true,
								});
								if (n && /^\d+$/.test(n))
									void command(
										(v === "Unban" ? "unban " : "whitelist remove ") + n,
									);
							}}
						>
							{v}
						</button>
					))}
				</div>
			</section>
			<Console s={s} ask={ask} send={send} />
		</>
	);
}
