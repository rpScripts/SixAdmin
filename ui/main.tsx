import { ClaimServer } from "./claim";
import { t, german } from "./language";
import { Server, Publication, Status, Team } from "./server";
import { Archive } from "./archive";
import { Admins, Chat, Updates, available } from "./extensions";
import {
	MessageSquare,
	Download,
	Settings,
	Radio,
	UserCog,
} from "lucide-react";
import { useQuestion } from "./dialog";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import {
	Palette,
	Layers,
	CalendarClock,
	DatabaseBackup,
	House,
	Terminal,
	Users,
	ShieldCheck,
	Puzzle,
	Gamepad2,
	RotateCw,
	Square,
	Play,
	Laptop,
	LogOut,
} from "lucide-react";
import { type Snapshot, type Send, post } from "./model";
import { Console, Overview } from "./dashboard";
import { Players, Moderation, Resources } from "./management";
import { Appearance, themeStyle } from "./appearance";
import { Backups } from "./backups";
import { Operations } from "./operations";
import "./style.css";
import { LiveMap, Reports } from "./field";
import { MapPinned, Inbox } from "lucide-react";
const tabs = {
	Overview: House,
	Console: Terminal,
	Chat: MessageSquare,
	Admins: ShieldCheck,
	Updates: Download,
	Players: Users,
	"Live map": MapPinned,
	Reports: Inbox,
	Moderation: ShieldCheck,
	Resources: Puzzle,
	Server: Settings,
	Operations: CalendarClock,
	Team: UserCog,
	Community: Radio,
	Backups: DatabaseBackup,
	Appearance: Palette,
};
const brand = (
	<div className="brand">
		<Layers />
		SixAdmin
	</div>
);
function App() {
	const { ask, dialog } = useQuestion();
	const [tab, go] = useState("Overview");
	const [s, update] = useState<Snapshot | null>(null);
	const [connected, online] = useState(false);
	const [error, warn] = useState("");
	const [sixm, enableSixm] = useState(false);
	const failed = german
		? "SixM-Anmeldung fehlgeschlagen. Prüfe die Konto-Zuordnung."
		: "SixM sign-in failed. Check your account mapping.";
	useEffect(() => {
		void fetch("/login/sixm")
			.then((r) => r.json())
			.then((value) => enableSixm(value === true))
			.catch(() => enableSixm(false));
		const match = /^#sixadmin=([a-f0-9]{64})\.([a-zA-Z0-9_-]{43})$/.exec(
			location.hash,
		);
		if (!match) return;
		history.replaceState(null, "", "/");
		void post("/login/sixm/finish", { state: match[1], code: match[2] })
			.then(() => online(true))
			.catch(() => warn(failed));
	}, [failed]);
	useEffect(() => {
		if (!connected) return;
		const events = new EventSource("/api/events");
		events.onmessage = (e) => {
			if (e.data) {
				const next = JSON.parse(e.data);
				if (next.role === "bridge") {
					warn("Service account. Use a dashboard account.");
					online(false);
					return;
				}
				update(next);
			}
		};
		events.onerror = () => {
			events.close();
			online(false);
			go("Overview");
			update(null);
			warn("Disconnected. Sign in again.");
		};
		return () => events.close();
	}, [connected]);
	const send: Send = async (kind, value = "", key = "") => {
		try {
			await post("/api/action", { kind, value, key });
			warn("");
			return true;
		} catch (err) {
			warn(String(err));
			return false;
		}
	};
	if (!s)
		return (
			<main className="login">
				{brand}
				<a className="lang" href={german ? "?lang=en" : "?lang=de"}>
					{german ? "English" : "Deutsch"}
				</a>
				<form
					className="card"
					onSubmit={async (e) => {
						e.preventDefault();
						const form = e.currentTarget;
						try {
							const fields = new FormData(form);
							await post("/login", {
								username: fields.get("username"),
								password: fields.get("password"),
							});
							form.reset();
							warn("");
							online(true);
						} catch (err) {
							warn(String(err));
						}
					}}
				>
					<h1>{t("Local sign in")}</h1>
					{sixm && (
						<button
							type="button"
							onClick={async () => {
								try {
									const response = await fetch("/login/sixm", {
										method: "POST",
										headers: { "X-SixAdmin": "1" },
									});
									if (!response.ok) throw Error();
									location.assign(await response.json());
								} catch {
									warn(failed);
								}
							}}
						>
							{german ? "Mit SixM anmelden" : "Sign in with SixM"}
						</button>
					)}
					<label>
						{t("Username")}
						<input
							name="username"
							autoComplete="username"
							defaultValue="operator"
							required
						/>
					</label>
					<label>
						{t("Password")}
						<input
							name="password"
							type="password"
							autoComplete="current-password"
							required
						/>
					</label>
					{error && <p role="alert">{error}</p>}
					<button type="submit" className="primary">
						{t("Sign in")}
					</button>
				</form>
			</main>
		);
	const operator = s.role === "operator";
	const viewer = s.role === "viewer";
	const running = s.status === "Running";
	const panel = { s, send, ask };
	return (
		<div className="app" style={themeStyle(s.appearance)}>
			{dialog}
			<aside>
				{brand}
				<nav>
					{Object.entries(tabs)
						.filter(
							([name]) =>
								operator ||
								(name === "Server" && s.scopes?.includes("world") && running) ||
								name === "Overview" ||
								name === "Resources" ||
								(!viewer &&
									["Players", "Moderation", "Live map", "Reports"].includes(
										name,
									)),
						)
						.map(([name, Icon]) => (
							<button
								type="button"
								key={t(name)}
								aria-current={tab === name ? "page" : undefined}
								onClick={() => {
									go(name);
									warn("");
								}}
							>
								<Icon />
								{t(name)}
								{name === "Updates" && available(s) && (
									<strong className="good" title={t("Update available")}>
										{" "}
										↑ {s.release.latest}
									</strong>
								)}
							</button>
						))}
				</nav>
				<button
					type="button"
					className="logout"
					aria-label={t("Sign out")}
					onClick={async () => {
						await post("/api/logout", {});
						location.reload();
					}}
				>
					<Laptop />
					<span className="account">
						{s.username}
						<small>{operator ? t("Full access") : s.role}</small>
					</span>
					<LogOut />
				</button>
			</aside>
			<main>
				<header>
					<div className="identity">
						<Gamepad2 />
						<div>
							<div className="title">
								{s.name}
								<small className={running ? "good" : ""}>● {t(s.status)}</small>
							</div>
							<small>
								SixM
								{running && (
									<span
										className={
											s.native_players && s.native_resources ? "good" : ""
										}
									>
										{s.native_players && s.native_resources
											? " · Native JSON"
											: " · Console"}
									</span>
								)}
								{s.address && `　·　${s.address}`}
								{s.slots !== null && `　·　${s.slots} slots`}
							</small>
						</div>
					</div>
					{!operator &&
						s.scopes?.includes("restart") &&
						running &&
						!s.restart && (
							<button
								type="button"
								onClick={async () => {
									if (
										(await ask({
											title: "Restart?",
											description: "Disconnect all players in 30 seconds.",
											action: t("Restart"),
										})) !== null
									)
										await send("restart", "30");
								}}
							>
								{t("Restart")}
							</button>
						)}
					{operator && (
						<div className="actions">
							{running && s.updating && (
								<button type="button" onClick={() => send("cancel_update")}>
									{t("Cancel update")}
								</button>
							)}
							{running &&
								!s.updating &&
								(s.restart ? (
									<button type="button" onClick={() => send("cancel")}>
										{"Cancel " +
											(s.backup_next === s.restart ? "backup" : "restart")}{" "}
										· {Math.max(0, s.restart - Math.floor(Date.now() / 1000))}s
									</button>
								) : (
									<button
										type="button"
										onClick={async () => {
											const delay = await ask({
												title: t("Restart SixM"),
												description: t(
													"Players will disconnect. Use 0 for an immediate restart or set a delay of up to 24 hours.",
												),
												action: t("Restart"),
												field: t("Delay in seconds"),
												initial: "30",
												number: true,
												delay: true,
											});
											if (delay !== null) void send("restart", delay);
										}}
									>
										<RotateCw />
										{t("Restart")}
									</button>
								))}
							{["Stopped", "Failed"].includes(s.status) ? (
								<button
									type="button"
									className="primary"
									onClick={() => send("start")}
								>
									<Play />
									{t("Start server")}
								</button>
							) : (
								<button
									type="button"
									disabled={s.status === "Stopping"}
									onClick={async () => {
										if (
											(await ask({
												title: t("Stop server?"),
												description: t(
													"All players will disconnect. The server will stay offline until you start it again.",
												),
												action: t("Stop server"),
												danger: true,
											})) !== null
										)
											void send("stop");
									}}
								>
									<Square />
									{t("Stop")}
								</button>
							)}
						</div>
					)}
				</header>
				{error && (
					<div role="alert">
						{error}{" "}
						<button type="button" onClick={() => warn("")}>
							{t("Dismiss")}
						</button>
					</div>
				)}
				<h1>{t(tab)}</h1>
				{operator && tab === "Chat" && <Chat {...panel} />}
				{operator && tab === "Admins" && <Admins {...panel} />}
				{operator && tab === "Updates" && <Updates {...panel} />}
				{tab === "Overview" && (
					<>
						<Overview s={s} />
						{!viewer && <Console {...panel} />}
					</>
				)}
				{tab === "Console" && operator && (
					<>
						<Console full {...panel} />
						<Archive />
					</>
				)}
				{tab === "Server" && (operator || s.scopes?.includes("world")) && (
					<Server {...panel} />
				)}
				{tab === "Team" && operator && <Team {...panel} />}
				{tab === "Community" && operator && (
					<>
						{s.username === "operator" && <ClaimServer />}
						<Publication {...panel} />
					</>
				)}
				{tab === "Players" && <Players {...panel} />}
				{tab === "Live map" && !viewer && <LiveMap {...panel} />}
				{tab === "Reports" && !viewer && <Reports {...panel} />}
				{tab === "Moderation" && <Moderation {...panel} />}
				{tab === "Appearance" && operator && <Appearance {...panel} />}
				{tab === "Backups" && operator && <Backups {...panel} />}
				{tab === "Operations" && operator && <Operations {...panel} />}
				{tab === "Resources" && <Resources {...panel} />}
			</main>
		</div>
	);
}
createRoot(document.getElementById("root") as HTMLElement).render(
	location.pathname === "/status" ? <Status /> : <App />,
);
