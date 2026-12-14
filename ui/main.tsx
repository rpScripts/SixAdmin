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
const tabs = {
	Overview: House,
	Console: Terminal,
	Players: Users,
	Moderation: ShieldCheck,
	Resources: Puzzle,
	Operations: CalendarClock,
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
	useEffect(() => {
		if (!connected) return;
		const events = new EventSource("/api/events");
		events.onmessage = (e) => {
			if (e.data) update(JSON.parse(e.data));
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
					<h1>Local sign in</h1>
					<label>
						Username
						<input
							name="username"
							autoComplete="username"
							defaultValue="operator"
							required
						/>
					</label>
					<label>
						Password
						<input
							name="password"
							type="password"
							autoComplete="current-password"
							required
						/>
					</label>
					{error && <p role="alert">{error}</p>}
					<button type="submit" className="primary">
						Sign in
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
								name === "Overview" ||
								name === "Resources" ||
								(!viewer && ["Players", "Moderation"].includes(name)),
						)
						.map(([name, Icon]) => (
							<button
								type="button"
								key={name}
								aria-current={tab === name ? "page" : undefined}
								onClick={() => {
									go(name);
									warn("");
								}}
							>
								<Icon />
								{name}
							</button>
						))}
				</nav>
				<button
					type="button"
					className="logout"
					aria-label="Sign out"
					onClick={async () => {
						await post("/api/logout", {});
						location.reload();
					}}
				>
					<Laptop />
					<span className="account">
						{s.username}
						<small>{operator ? "Full access" : s.role}</small>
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
								<small className={running ? "good" : ""}>● {s.status}</small>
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
								{s.slots && `　·　${s.slots} slots`}
							</small>
						</div>
					</div>
					{operator && (
						<div className="actions">
							{running &&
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
												title: "Restart SixM",
												description:
													"Players will disconnect. Use 0 for an immediate restart or set a delay of up to 24 hours.",
												action: "Restart",
												field: "Delay in seconds",
												initial: "30",
												number: true,
												delay: true,
											});
											if (delay !== null) void send("restart", delay);
										}}
									>
										<RotateCw />
										Restart
									</button>
								))}
							{["Stopped", "Failed"].includes(s.status) ? (
								<button
									type="button"
									className="primary"
									onClick={() => send("start")}
								>
									<Play />
									Start server
								</button>
							) : (
								<button
									type="button"
									disabled={s.status === "Stopping"}
									onClick={async () => {
										if (
											(await ask({
												title: "Stop server?",
												description:
													"All players will disconnect. The server will stay offline until you start it again.",
												action: "Stop server",
												danger: true,
											})) !== null
										)
											void send("stop");
									}}
								>
									<Square />
									Stop
								</button>
							)}
						</div>
					)}
				</header>
				{error && (
					<div role="alert">
						{error}{" "}
						<button type="button" onClick={() => warn("")}>
							Dismiss
						</button>
					</div>
				)}
				<h1>{tab}</h1>
				{tab === "Overview" && (
					<>
						<Overview s={s} />
						{!viewer && <Console {...panel} />}
					</>
				)}
				{tab === "Console" && <Console full {...panel} />}
				{tab === "Players" && <Players {...panel} />}
				{tab === "Moderation" && <Moderation {...panel} />}
				{tab === "Appearance" && operator && <Appearance {...panel} />}
				{tab === "Backups" && operator && <Backups {...panel} />}
				{tab === "Operations" && operator && <Operations {...panel} />}
				{tab === "Resources" && <Resources {...panel} />}
			</main>
		</div>
	);
}
createRoot(document.getElementById("root") as HTMLElement).render(<App />);
