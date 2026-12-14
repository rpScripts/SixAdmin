import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import {
	Layers,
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
import "./style.css";
const tabs = {
	Overview: House,
	Console: Terminal,
	Players: Users,
	Moderation: ShieldCheck,
	Resources: Puzzle,
};
const brand = (
	<div className="brand">
		<Layers />
		SixAdmin
	</div>
);
function App() {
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
							await post("/login", new FormData(form).get("password"));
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
						Operator password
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
	const running = s.status === "Running";
	const panel = { s, send };
	return (
		<div className="app">
			<aside>
				{brand}
				<nav>
					{Object.entries(tabs).map(([name, Icon]) => (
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
					onClick={async () => {
						await post("/api/logout", {});
						location.reload();
					}}
				>
					<Laptop />
					Local session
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
								SixM{s.address && `　·　${s.address}`}
								{s.slots && `　·　${s.slots} slots`}
							</small>
						</div>
					</div>
					<div className="actions">
						{running &&
							(s.restart ? (
								<button type="button" onClick={() => send("cancel")}>
									Cancel restart ·{" "}
									{Math.max(0, s.restart - Math.floor(Date.now() / 1000))}s
								</button>
							) : (
								<button
									type="button"
									onClick={() => {
										const delay = prompt(
											"Restart SixM in how many seconds? Use 0 for immediate restart.",
											"30",
										);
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
								onClick={() => {
									if (confirm("Stop the server and disconnect all players?"))
										void send("stop");
								}}
							>
								<Square />
								Stop
							</button>
						)}
					</div>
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
						<Console {...panel} />
					</>
				)}
				{tab === "Console" && <Console full {...panel} />}
				{tab === "Players" && <Players {...panel} />}
				{tab === "Moderation" && <Moderation {...panel} />}
				{tab === "Resources" && <Resources {...panel} />}
			</main>
		</div>
	);
}
createRoot(document.getElementById("root") as HTMLElement).render(<App />);
