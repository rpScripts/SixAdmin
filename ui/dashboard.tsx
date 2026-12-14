import { useEffect, useRef, useState } from "react";
import {
	Users,
	Cpu,
	MemoryStick,
	Clock3,
	Terminal,
	Pause,
	Play,
	Trash2,
	ChevronRight,
} from "lucide-react";
import { duration, type Snapshot, type Panel } from "./model";
export function Overview({ s }: { s: Snapshot }) {
	const last = Math.floor(Date.now() / 1000);
	const max = Math.max(4, ...s.activity.map((p) => p[1]));
	const points = s.activity.map(([t, v]) => [
		Math.max(0, 1000 - ((last - t) * 1000) / 300),
		145 - (v * 140) / max,
	]);
	const stats = [
		{
			icon: Users,
			label: "Players",
			value: s.players.length + (s.slots ? ` / ${s.slots}` : ""),
		},
		{ icon: Cpu, label: "CPU usage", value: `${s.cpu.toFixed(1)} %` },
		{
			icon: MemoryStick,
			label: "Memory",
			value: `${(s.memory / 1048576).toFixed(1)} MB`,
		},
		{ icon: Clock3, label: "Uptime", value: duration(s.uptime) },
	];
	return (
		<>
			<section className="stats">
				{stats.map(({ icon: Icon, label, value }) => (
					<div className="card stat" key={label}>
						<Icon size={30} />
						<div>
							{label}
							<strong>{value}</strong>
						</div>
					</div>
				))}
			</section>
			<section className="card chart">
				<h2>
					<Users />
					Player activity <small>Last 5 minutes</small>
				</h2>
				<div className="plot">
					<div className="axis">
						{[4, 3, 2, 1, 0].map((n) => (
							<span key={n}>{Math.round((max * n) / 4)}</span>
						))}
					</div>
					<svg
						role="img"
						aria-label="Online players over the last five minutes"
						viewBox="0 0 1000 150"
						preserveAspectRatio="none"
					>
						{[0, 200, 400, 600, 800, 1000].map((x) => (
							<path key={x} d={`M${x} 5V145`} />
						))}
						{[5, 40, 75, 110, 145].map((y) => (
							<path key={y} d={`M0 ${y}H1000`} />
						))}
						<polyline points={points.map((p) => p.join(",")).join(" ")} />
					</svg>
					<div className="times">
						{[5, 4, 3, 2, 1, 0].map((i) => (
							<span key={i}>{i ? `-${i}m` : "Now"}</span>
						))}
					</div>
				</div>
			</section>
		</>
	);
}
export function Console({ s, send, full = false }: { full?: boolean } & Panel) {
	const [paused, pause] = useState<Snapshot["logs"] | null>(null);
	const [from, clear] = useState(0);
	const [filter, search] = useState("");
	const [cmd, set] = useState("");
	const box = useRef<HTMLDivElement>(null);
	const rows = paused ?? s.logs;
	const latest = rows.at(-1)?.[0];
	useEffect(() => {
		if (!paused && latest && box.current)
			box.current.scrollTop = box.current.scrollHeight;
	}, [latest, paused]);
	return (
		<section className={`card console ${full ? "full" : ""}`}>
			<div className="bar">
				<h2>
					<Terminal />
					Live console
				</h2>
				<div className="actions">
					<small className="stream">{paused ? "Paused" : "Streaming"}</small>
					<button
						type="button"
						className="icon"
						aria-label={paused ? "Resume" : "Pause"}
						onClick={() => pause(paused ? null : s.logs)}
					>
						{paused ? <Play /> : <Pause />}
					</button>
					<button
						type="button"
						className="icon"
						aria-label="Clear view"
						onClick={() => clear(latest ?? 0)}
					>
						<Trash2 />
					</button>
				</div>
			</div>
			{full && (
				<input
					aria-label="Filter logs"
					placeholder="Filter logs…"
					value={filter}
					onChange={(e) => search(e.target.value)}
				/>
			)}
			<div className="logs" ref={box}>
				{!latest && "Start SixM to stream server output."}
				{rows
					.filter(
						([id, l]) =>
							id > from && l.toLowerCase().includes(filter.toLowerCase()),
					)
					.map(([id, line]) => {
						const [, time, , body] =
							line.match(/^((\d\d:\d\d:\d\d) )?(.*)$/) ?? [];
						return (
							<div
								key={id}
								className={
									/error|failed|warning/i.test(line)
										? "warn"
										: /started| in;/.test(line)
											? "good"
											: ""
								}
							>
								<time>{time}</time>
								{body}
							</div>
						);
					})}
			</div>
			<form
				onSubmit={async (e) => {
					e.preventDefault();
					if (await send("command", cmd)) set("");
				}}
			>
				<ChevronRight />
				<input
					aria-label="Command"
					disabled={s.status !== "Running"}
					value={cmd}
					onChange={(e) => set(e.target.value)}
					placeholder="Type a command (help, world, say Hello…)"
					required
				/>
				<button
					className="primary"
					type="submit"
					disabled={s.status !== "Running"}
				>
					Send
				</button>
			</form>
		</section>
	);
}
