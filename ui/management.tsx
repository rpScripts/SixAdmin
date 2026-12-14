import { useState } from "react";
import { duration, type Panel, type Player } from "./model";
import { Console } from "./dashboard";
export function Players({ s, send }: Panel) {
	const [query, filter] = useState("");
	function moderate(p: Player, verb: string) {
		const reason =
			verb === "whitelist add"
				? ""
				: prompt(
						verb +
							" " +
							p.name +
							" #" +
							p.id +
							"? Enter an optional reason (160 characters).",
					);
		if (reason !== null)
			void send("command", `${verb} #${p.id} ${reason}`, p.key);
	}
	return (
		<>
			<section className="card list">
				<h2>Online · {s.players.length}</h2>
				{!s.players.length && <p>No players connected.</p>}
				{s.players.map((p) => (
					<div className="row" key={p.key}>
						<div>
							<b>
								#{p.id}　{p.name}
							</b>
							<small>{p.key}</small>
						</div>
						<div className="actions">
							{["whitelist add", "kick", "ban"].map((v) => (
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
			<section className="card list">
				<h2>Recent players</h2>
				<p>
					Estimated playtime by short key. Keys can change or collide. Verify
					identity before taking action.
				</p>
				<input
					aria-label="Search history"
					value={query}
					onChange={(e) => filter(e.target.value)}
					placeholder="Search name or short key…"
				/>
				{s.history
					.filter((p) =>
						(p.name + p.key).toLowerCase().includes(query.toLowerCase()),
					)
					.map((p) => (
						<div className="row" key={p.key}>
							<div>
								<b>{p.name}</b>
								<small>
									{p.key} · {duration(p.seconds)} ·{" "}
									{new Date(p.last * 1000).toLocaleString()}
								</small>
								{p.note && <p>{p.note}</p>}
							</div>
							<button
								type="button"
								onClick={() => {
									const note = prompt("Private note (500 characters)", p.note);
									if (note !== null) void send("note", note, p.key);
								}}
							>
								{p.note ? "Edit note" : "Add note"}
							</button>
						</div>
					))}
			</section>
		</>
	);
}
export function Resources({ s, send }: Panel) {
	const [query, filter] = useState("");
	return (
		<section className="card list">
			<h2>
				{s.resources.filter((r) => r.running).length} of {s.resources.length}{" "}
				running
			</h2>
			<input
				aria-label="Find resource"
				value={query}
				onChange={(e) => filter(e.target.value)}
				placeholder="Find a resource…"
			/>
			{s.resources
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
							{(r.running ? ["Restart", "Stop"] : ["Start"]).map((v) => (
								<button
									type="button"
									key={v}
									onClick={() => {
										if (v === "Start" || confirm(`${v} resource ${r.name}?`))
											void send("command", `${v.toLowerCase()} ${r.name}`);
									}}
								>
									{v}
								</button>
							))}
						</div>
					</div>
				))}
			{!s.resources.length && <p>Waiting for a resource report from SixM.</p>}
		</section>
	);
}
export function Moderation({ s, send }: Panel) {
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
					Results appear in the console below. Use Players to kick, ban or
					invite a connected player.
				</p>
				<div className="actions">
					{Object.entries({
						"List bans": "bans",
						"List invitations": "whitelist",
						Refusals: "whitelist refused",
						"Enable whitelist": "whitelist on",
						"Open server": "whitelist off",
					}).map(([label, v]) => (
						<button
							type="button"
							key={v}
							onClick={() => {
								if (
									v === "whitelist on" &&
									!confirm(
										"Invite everyone currently connected and enable the whitelist?",
									)
								)
									return;
								if (
									v === "whitelist off" &&
									!confirm("Disable the whitelist? Anyone can join.")
								)
									return;
								void command(v);
							}}
						>
							{label}
						</button>
					))}
					{["Unban", "Remove invitation"].map((v) => (
						<button
							type="button"
							key={v}
							onClick={() => {
								const n = prompt(`${v} by record number (not the player ID)`);
								if (n && /^\d+$/.test(n) && confirm(`${v} record ${n}?`))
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
			<Console s={s} send={send} />
		</>
	);
}
