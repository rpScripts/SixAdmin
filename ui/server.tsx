import { t } from "./language";
import { useEffect, useState } from "react";
import { Copy, Globe, CloudSun, ShieldCheck, Radio } from "lucide-react";
import { type Panel, type Snapshot, duration } from "./model";

export type World = {
	time: string;
	weather: string;
	ambient: boolean;
	traffic: number;
	people: number;
};
type AdminTag = {
	text: string;
	color: string;
	bold: boolean;
	brackets: boolean;
	enabled: boolean;
};
export type Settings = {
	admin_tag: AdminTag;
	issue: string | null;
	revision: string;
	name: string;
	slots: number;
	description: string;
	tags: string[];
	welcome: string;
	who: string;
	world: World;
};
export type Community = {
	enabled: boolean;
	brand: string;
	tagline: string;
	website: string;
	discord: string;
	address: string;
	logo: string;
	links: [string, string][];
	invite: boolean;
	names: boolean;
};
const defaults = {
	time: "12:00",
	weather: "cycle",
	ambient: true,
	traffic: 0.6,
	people: 1,
};
function WorldFields({
	world,
	edit,
}: {
	world: World;
	edit: (v: World) => void;
}) {
	return (
		<div className="fields">
			<label>
				{t("Game time")}
				<input
					required
					type="time"
					value={world.time}
					onChange={(e) => edit({ ...world, time: e.target.value })}
				/>
			</label>
			<label>
				{t("Weather")}
				<select
					value={world.weather}
					onChange={(e) => edit({ ...world, weather: e.target.value })}
				>
					{Array.from(
						new Set([
							"cycle",
							"none",
							"sunny",
							"clear",
							"clouds",
							"overcast",
							"fog",
							"drizzle",
							"rain",
							"thunder",
							"hurricane",
							world.weather,
						]),
					).map((w) => (
						<option key={w}>{w}</option>
					))}
				</select>
			</label>
			{(["traffic", "people"] as const).map((field) => (
				<label key={field}>
					{field === "traffic" ? t("Traffic") : t("Pedestrians")} ·{" "}
					{Math.round(world[field] * 100)}%
					<input
						type="range"
						min="0"
						max="1"
						step="0.01"
						value={world[field]}
						onChange={(e) =>
							edit({ ...world, [field]: Number(e.target.value) })
						}
					/>
				</label>
			))}
			<label className="check">
				<input
					type="checkbox"
					checked={world.ambient}
					onChange={(e) => edit({ ...world, ambient: e.target.checked })}
				/>
				{t("Ambient traffic and pedestrians")}
			</label>
		</div>
	);
}
function CopyField({ title, value }: { title: string; value: string }) {
	const [result, set] = useState("Copy");
	return (
		<div className="row">
			<div>
				<small>{title}</small>
				<code>{value}</code>
			</div>
			<button
				type="button"
				onClick={async () => {
					try {
						await navigator.clipboard.writeText(value);
						set("Copied");
					} catch {
						set("Select text");
					}
					setTimeout(() => set("Copy"), 2000);
				}}
			>
				<Copy size={15} />
				{t(result)}
			</button>
		</div>
	);
}
function ServerHealth({ s }: { s: Snapshot }) {
	const installed = Object.entries(s.inventory ?? {});
	const live = s.status === "Running" && s.resources.length > 0;
	const running = new Set(
		s.resources.filter((r) => r.running).map((r) => r.name),
	);
	const stopped = live
		? installed
				.filter(([name, auto]) => auto && !running.has(name))
				.map(([name]) => name)
		: [];
	const issue = !s.settings
		? "Check server.toml syntax and admin tag field types."
		: s.settings.issue;
	return (
		<section className="card list">
			<h2>
				<ShieldCheck />
				{t("Server health")}
			</h2>
			<div className="row">
				<div>
					server.toml
					<small className={issue || s.unconfirmed ? "warn" : "good"}>
						{t(
							issue ??
								(s.unconfirmed
									? "Pending startup verification"
									: "Listing, world and admin tag pass panel checks"),
						)}
					</small>
				</div>
			</div>
			<div className="row">
				<div>
					{t("Resources")} · {installed.length} {t("detected on disk")}
					{!installed.length && (
						<small className="warn">
							{t("Check the resources folder and manifest files.")}
						</small>
					)}
					{live ? (
						<small>
							{running.size} / {s.resources.length} {t("running")}
						</small>
					) : (
						<small>{t("Waiting for live resource data")}</small>
					)}
					{stopped.length > 0 && (
						<small className="warn">
							{t("Autostart enabled but not running")} · {stopped.join(", ")}.{" "}
							{t("Check Resources and Console.")}
						</small>
					)}
					{live && !running.has("chat") && (
						<small className="warn">
							{t("Chat is inactive. Check the chat resource for admin tags.")}
						</small>
					)}
				</div>
			</div>
		</section>
	);
}
function TagFields({
	tag,
	edit,
}: {
	tag: AdminTag;
	edit: (tag: AdminTag) => void;
}) {
	const word = tag.text.trim();
	const invalid = !word || Array.from(word).length > 16;
	return (
		<>
			<h3>{t("Admin tag")} · SixM 192+</h3>
			<div className="fields">
				<label>
					{t("Tag text")}
					<input
						required
						value={tag.text}
						aria-invalid={invalid}
						onChange={(e) => edit({ ...tag, text: e.target.value })}
					/>
				</label>
				<label>
					{t("Tag color")}
					<input
						type="color"
						value={tag.color}
						onChange={(e) => edit({ ...tag, color: e.target.value })}
					/>
				</label>
				{(["enabled", "brackets", "bold"] as const).map((key) => (
					<label key={key} className="check">
						<input
							type="checkbox"
							checked={tag[key]}
							onChange={(e) => edit({ ...tag, [key]: e.target.checked })}
						/>
						{t({ enabled: "Enabled", brackets: "Brackets", bold: "Bold" }[key])}
					</label>
				))}
			</div>
			{invalid && <small role="alert">{t("Enter 1–16 characters.")}</small>}
			<div className="row">
				<small>{t("Chat preview")}</small>
				<div
					style={{
						background: "#15171c",
						color: "#fff",
						padding: "8px 12px",
						borderRadius: 6,
						overflowWrap: "anywhere",
					}}
				>
					{tag.enabled && (
						<span
							style={{ color: tag.color, fontWeight: tag.bold ? 700 : 400 }}
						>
							{tag.brackets ? `[${word}]` : word}{" "}
						</span>
					)}
					Alex: {t("Welcome!")}
				</div>
			</div>
		</>
	);
}
function Editor({ s, send, ask, initial }: Panel & { initial: Settings }) {
	const [cfg, set] = useState(initial);
	const [tags, tag] = useState(initial.tags.join(", "));
	const offline = ["Stopped", "Failed"].includes(s.status);
	return (
		<section className="card list">
			<h2>
				<Globe />
				{t("Server settings")}
				<small>server.toml</small>
			</h2>
			{s.status === "Running" && (
				<p>
					{t(
						s.queued
							? "Settings restart queued"
							: "Saving announces a restart in 30 seconds.",
					)}
				</p>
			)}
			{s.unconfirmed && (
				<div className="row">
					<p>
						{t(
							"Saved. Start SixM to verify the configuration. An early startup failure restores the previous file.",
						)}
					</p>
					<button
						disabled={!offline}
						type="button"
						onClick={() => send("rollback")}
					>
						{t("Roll back")}
					</button>
				</div>
			)}
			<form
				className="stack"
				onSubmit={async (e) => {
					e.preventDefault();
					if (
						(await ask({
							title: t(
								offline
									? "Save server settings?"
									: "Save and restart in 30 seconds?",
							),
							description: t(
								"A local backup will be kept. Friends and everyone allow connections from outside your home. Everyone also lists the server publicly.",
							),
							action: t("Save settings"),
						})) !== null
					)
						await send(
							offline ? "settings" : "settings_restart",
							JSON.stringify({
								...cfg,
								tags: tags
									.split(",")
									.map((t) => t.trim())
									.filter(Boolean),
							}),
						);
				}}
			>
				<fieldset
					disabled={
						(!offline &&
							(s.status !== "Running" || !!s.restart || s.updating)) ||
						s.unconfirmed
					}
				>
					<div className="actions">
						{t("Templates")}
						{(["Home", "Friends", "Public"] as const).map((name, i) => (
							<button
								type="button"
								key={name}
								onClick={() =>
									set({
										...cfg,
										who: ["home", "friends", "everyone"][i],
										slots: [8, 16, 64][i],
										world: { ...defaults, traffic: [0.3, 0.5, 0.6][i] },
									})
								}
							>
								{name}
							</button>
						))}
					</div>
					<div className="fields">
						<label>
							{t("Server name")}
							<input
								required
								maxLength={48}
								value={cfg.name}
								onChange={(e) => set({ ...cfg, name: e.target.value })}
							/>
						</label>
						<label>
							{t("Player slots")}
							<input
								required
								type="number"
								min={0}
								max={1024}
								value={cfg.slots}
								onChange={(e) => set({ ...cfg, slots: Number(e.target.value) })}
							/>
						</label>
						<label>
							{t("Discovery")}
							<select
								value={cfg.who}
								onChange={(e) => set({ ...cfg, who: e.target.value })}
							>
								<option>home</option>
								<option>friends</option>
								<option>everyone</option>
							</select>
						</label>
						<label>
							{t("Tags · comma separated")}
							<input value={tags} onChange={(e) => tag(e.target.value)} />
						</label>
						<label>
							{t("Description")}
							<input
								maxLength={300}
								value={cfg.description}
								onChange={(e) => set({ ...cfg, description: e.target.value })}
							/>
						</label>
						<label>
							{t("Welcome message")}
							<input
								maxLength={160}
								value={cfg.welcome}
								onChange={(e) => set({ ...cfg, welcome: e.target.value })}
							/>
						</label>
					</div>
					<TagFields
						tag={cfg.admin_tag}
						edit={(admin_tag) => set({ ...cfg, admin_tag })}
					/>
					<h3>{t("World at startup")}</h3>
					<WorldFields
						world={cfg.world}
						edit={(world) => set({ ...cfg, world })}
					/>
					<button
						disabled={
							!cfg.admin_tag.text.trim() ||
							Array.from(cfg.admin_tag.text.trim()).length > 16
						}
						type="submit"
						className="primary"
					>
						{t("Save settings")}
					</button>
				</fieldset>
			</form>
		</section>
	);
}
export function Server(panel: Panel) {
	const { s, send, ask } = panel;
	const operator = s.role === "operator";
	const [world, edit] = useState(s.settings?.world ?? defaults);
	const [sent, setSent] = useState(false);
	const live = s.status === "Running";
	return (
		<>
			{operator && <ServerHealth s={s} />}
			{live && (
				<section className="card list">
					<h2>
						<CloudSun />
						{t("Live world")}
					</h2>
					<p>
						{t(
							"Starts with startup defaults. Changes last until the next restart.",
						)}
					</p>
					<WorldFields
						world={world}
						edit={(v) => {
							edit(v);
							setSent(false);
						}}
					/>
					<div className="actions">
						<button
							type="button"
							className="primary"
							onClick={async () =>
								setSent(await send("world", JSON.stringify(world)))
							}
						>
							{t("Apply live")}
						</button>
						{operator && s.settings && (
							<button
								type="button"
								onClick={() =>
									send(
										"world_save",
										JSON.stringify(world),
										s.settings?.revision,
									).then(setSent)
								}
							>
								{t("Apply and save traffic and pedestrians")}
							</button>
						)}
						{sent && (
							<small>
								{t("Commands sent. Check the console for results.")}
							</small>
						)}
					</div>
					{operator && (
						<div className="row">
							<div>
								{t("Who can join")}
								<small>Saved by SixM · {s.settings?.who}</small>
							</div>
							<div className="actions">
								{["home", "friends", "everyone"].map((w) => (
									<button
										key={w}
										type="button"
										onClick={async () => {
											if (
												(await ask({
													title: t("Change visibility?"),
													description:
														"Friends allows remote invites. Everyone also lists the server publicly. SixM will try to save the change.",
													action: `Set ${w}`,
												})) !== null
											)
												await send("reach", w);
										}}
									>
										{w}
									</button>
								))}
							</div>
						</div>
					)}
					{operator && s.invite && s.settings?.who !== "home" && (
						<CopyField title={t("Invite code")} value={s.invite} />
					)}
					{operator && s.fingerprint && (
						<CopyField title={t("Certificate SHA-256")} value={s.fingerprint} />
					)}
				</section>
			)}
			{operator && s.settings && (
				<Editor key={s.settings.revision} {...panel} initial={s.settings} />
			)}
			{operator && (
				<section className="card list">
					<h2>SixAdmin companion</h2>
					<div className="row">
						<div>
							SixAdmin companion
							<small>
								F3 admin tools, private notices and resource events. Install
								while stopped.
							</small>
						</div>
						<button
							type="button"
							disabled={
								s.companion || !["Stopped", "Failed"].includes(s.status)
							}
							onClick={() => send("companion")}
						>
							{s.companion ? t("Installed") : t("Install companion")}
						</button>
					</div>
				</section>
			)}
		</>
	);
}
export function Team({ s, send, ask }: Panel) {
	return (
		<section className="card list">
			<h2>
				<ShieldCheck />
				{t("Team permissions")}
			</h2>
			<p>
				{t(
					"Permanent accounts use SIXADMIN_TEAM. Temporary access ends when SixAdmin exits. Revoking access signs the account out immediately.",
				)}
			</p>
			<form
				className="schedule"
				onSubmit={async (e) => {
					e.preventDefault();
					const form = e.currentTarget;
					const fields = new FormData(form);
					if (
						await send(
							"account_add",
							JSON.stringify({
								role: fields.get("role"),
								password: fields.get("password"),
							}),
							String(fields.get("username")),
						)
					)
						form.reset();
				}}
			>
				<label>
					{t("Username")}
					<input
						name="username"
						required
						pattern="[A-Za-z0-9_\-]{1,32}"
						autoComplete="off"
						maxLength={32}
					/>
				</label>
				<label>
					{t("Password")}
					<input
						name="password"
						required
						type="password"
						autoComplete="new-password"
						minLength={12}
						maxLength={256}
					/>
				</label>
				<label>
					{t("Role")}
					<select name="role">
						<option value="viewer">{t("Viewer")}</option>
						<option value="moderator">Moderator</option>
					</select>
				</label>
				<button type="submit" className="primary">
					{t("Add temporary account")}
				</button>
			</form>
			{Object.entries(s.team).map(([name, role]) => {
				const list = s.grants[name] ?? [];
				return (
					<div className="row" key={name}>
						<div>
							<b>{name}</b>
							<small>
								{role}
								{s.temporary.includes(name) ? " · " + t("Temporary") : ""}
							</small>
						</div>
						{s.temporary.includes(name) && (
							<button
								type="button"
								className="danger"
								onClick={async () => {
									if (
										(await ask({
											title: name,
											description: t(
												"End all sessions and remove this temporary account?",
											),
											action: t("Revoke access"),
											danger: true,
										})) !== null
									)
										await send("account_revoke", "", name);
								}}
							>
								{t("Revoke access")}
							</button>
						)}
						{role === "moderator" && (
							<div className="actions">
								{["restart", "resources", "world", "invite"].map((v) => (
									<label className="check" key={v}>
										<input
											type="checkbox"
											checked={list.includes(v)}
											onChange={(e) =>
												send(
													"permissions",
													JSON.stringify(
														e.target.checked
															? [...list, v]
															: list.filter((w) => w !== v),
													),
													name,
												)
											}
										/>
										{v}
									</label>
								))}
							</div>
						)}
					</div>
				);
			})}
		</section>
	);
}
export function Publication({ s, send, ask }: Panel) {
	const [draft, set] = useState(s.community);
	const [error, fail] = useState("");
	async function upload(file: File) {
		fail("");
		try {
			if (
				file.size > 5000000 ||
				!["image/png", "image/jpeg", "image/webp"].includes(file.type)
			)
				throw Error();
			const img = await createImageBitmap(file);
			const canvas = document.createElement("canvas");
			const ratio = Math.min(1, 112 / Math.max(img.width, img.height));
			canvas.width = Math.max(1, Math.round(img.width * ratio));
			canvas.height = Math.max(1, Math.round(img.height * ratio));
			canvas
				.getContext("2d")
				?.drawImage(img, 0, 0, canvas.width, canvas.height);
			img.close();
			const logo = canvas.toDataURL();
			if (logo.length > 65536) throw Error();
			set((old) => ({ ...old, logo }));
			mark(false);
		} catch {
			fail("PNG, JPEG or WebP · max 5 MB");
		}
	}
	const [saved, mark] = useState(false);
	function patch(value: Partial<Community>) {
		mark(false);
		set({ ...draft, ...value });
	}
	return (
		<section className="card list">
			<h2>
				<Radio />
				{t("Public status")}
				<small>{s.community.enabled ? t("Enabled") : t("Off")}</small>
			</h2>
			<p>
				Anyone with access to the page can read these details without signing
				in. Only proxy the status routes and assets.
			</p>
			<div className="fields">
				{(
					["brand", "tagline", "website", "discord", "logo", "address"] as const
				).map((key, i) => (
					<label key={key}>
						{t(
							[
								"Community name",
								"Tagline",
								"Website · HTTPS",
								"Discord · HTTPS",
								"Logo URL · HTTPS",
								"Public join address",
							][i],
						)}
						<input
							value={
								key === "logo" && draft.logo.startsWith("data:")
									? ""
									: draft[key]
							}
							type={i >= 2 && i <= 4 ? "url" : "text"}
							onChange={(e) => patch({ [key]: e.target.value })}
						/>
					</label>
				))}
			</div>
			<label>
				{t("Upload logo")}
				<input
					type="file"
					accept="image/png,image/jpeg,image/webp"
					onChange={(e) => {
						const f = e.target.files?.[0];
						if (f) void upload(f);
					}}
				/>
			</label>
			{error && <p role="alert">{error}</p>}
			{draft.logo.startsWith("data:") && (
				<div className="actions">
					<img width="72" alt="Logo" src={draft.logo} />
					<button type="button" onClick={() => patch({ logo: "" })}>
						{t("Remove")}
					</button>
				</div>
			)}
			{draft.links.map(([label, url], i) => (
				<div className="fields" key={String(i)}>
					<label>
						{t("Label")}
						<input
							value={label}
							onChange={(e) =>
								patch({
									links: draft.links.map((v, j) =>
										i === j ? [e.target.value, url] : v,
									),
								})
							}
						/>
					</label>
					<label>
						HTTPS
						<input
							type="url"
							value={url}
							onChange={(e) =>
								patch({
									links: draft.links.map((v, j) =>
										i === j ? [label, e.target.value] : v,
									),
								})
							}
						/>
					</label>
					<button
						type="button"
						onClick={() =>
							patch({ links: draft.links.filter((_, j) => i !== j) })
						}
					>
						{t("Remove")}
					</button>
				</div>
			))}
			<button
				type="button"
				disabled={draft.links.length >= 12}
				onClick={() => patch({ links: [...draft.links, ["", ""]] })}
			>
				+ {t("Add link")}
			</button>
			{(["enabled", "names", "invite"] as const).map((key, i) => (
				<label className="check" key={key}>
					<input
						type="checkbox"
						checked={draft[key]}
						onChange={(e) => patch({ [key]: e.target.checked })}
					/>
					{t(
						[
							"Enable public page and JSON",
							"Publish player names and session durations",
							"Publish invite code and fingerprint",
						][i],
					)}
				</label>
			))}
			<div className="actions">
				<button
					className="primary"
					type="button"
					onClick={async () => {
						if (
							draft.enabled &&
							(await ask({
								title: t("Publish status?"),
								description:
									"Server name, description, counts and selected fields become public. A join address also publishes the certificate fingerprint.",
								action: t("Publish"),
							})) === null
						)
							return;
						mark(await send("community", JSON.stringify(draft)));
					}}
				>
					{t("Save page")}
				</button>
				{s.community.enabled && (
					<a
						href={`/status${location.search}`}
						target="_blank"
						rel="noreferrer"
					>
						{t("View page ↗")}
					</a>
				)}
				{saved && <small>{t("Saved")}</small>}
			</div>
		</section>
	);
}
type Public = Pick<
	Snapshot,
	"name" | "status" | "slots" | "uptime" | "invite" | "fingerprint"
> &
	Omit<Community, "names" | "enabled" | "invite"> & {
		description: string;
		players: string[];
		build: number | null;
		durations: number[];
		online: number;
	};
export function Status() {
	const [s, set] = useState<Public | null | undefined>();
	useEffect(() => {
		const refresh = async () => {
			try {
				const r = await fetch("/api/status");
				set(r.ok ? await r.json() : null);
			} catch {
				set(null);
			}
		};
		void refresh();
		const timer = setInterval(refresh, 10000);
		return () => clearInterval(timer);
	}, []);
	if (!s)
		return (
			<main className="public">
				<h1>{s === undefined ? t("Loading…") : t("Status unavailable")}</h1>
			</main>
		);
	return (
		<main className="public">
			<div className="brand">
				{s.logo && <img src={s.logo} alt="" referrerPolicy="no-referrer" />}
				{s.brand || s.name}
			</div>
			<p>{s.tagline}</p>
			<section className="card list">
				<small className={s.status === "Running" ? "good" : ""}>
					● {t(s.status)} · {duration(s.uptime)}{" "}
					{s.build && " · Build " + s.build}
				</small>
				<h1>{s.name}</h1>
				<p>{s.description}</p>
				<h2>
					{s.online} / {s.slots ?? "—"} players
				</h2>
				{s.players.length > 0 && (
					<p>
						{s.players
							.map((name, i) => name + " (" + duration(s.durations[i]) + ")")
							.join(" · ")}
					</p>
				)}
				{s.address && <CopyField title={t("Join address")} value={s.address} />}
				{s.invite && <CopyField title={t("Invite code")} value={s.invite} />}
				{s.fingerprint && (
					<CopyField title={t("Certificate SHA-256")} value={s.fingerprint} />
				)}
			</section>
			<div className="actions">
				{s.links.map(([l, u], i) => (
					<a key={l + String(i)} rel="noreferrer" href={u}>
						{l} ↗
					</a>
				))}
				{s.website && (
					<a rel="noreferrer" href={s.website}>
						Website ↗
					</a>
				)}
				{s.discord && (
					<a rel="noreferrer" href={s.discord}>
						Discord ↗
					</a>
				)}
			</div>
		</main>
	);
}
