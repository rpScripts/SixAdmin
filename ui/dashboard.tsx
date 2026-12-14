import { t } from "./language";
import { useArchive } from "./archive";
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
	const [metric, choose] = useState(1);
	const [windowSize, range] = useState(300);
	const last = Math.floor(Date.now() / 1000);
	const long = windowSize > 300;
	const { rows, error } = useArchive<Snapshot["activity"][number]>(
		long
			? windowSize === 86400
				? "24h"
				: windowSize === 604800
					? "7d"
					: "30d"
			: "skip",
		"",
		"",
		0,
		Math.floor(last / 60),
	);
	const samples = (long ? rows : s.activity).filter(
		(p) => p[0] >= last - windowSize,
	);
	const values = samples.map((p) => p[metric]);
	const max = Math.ceil(Math.max(4, ...values) / 4) * 4;
	const labels = ["", "Player activity", "CPU usage (%)", "Memory (MB)"];
	const colors = ["", "var(--accent)", "#60c3fc", "#67dfa8"];
	const points = samples.map(([t], i) => [
		Math.max(0, 1000 - ((last - t) * 1000) / windowSize),
		145 - (values[i] * 140) / max,
	]);
	const stats = [
		{
			icon: Users,
			label: t("Players"),
			value:
				(s.online ?? s.players.length) +
				(s.slots !== null ? ` / ${s.slots}` : ""),
		},
		{ icon: Cpu, label: t("CPU usage"), value: `${s.cpu.toFixed(1)} %` },
		{
			icon: MemoryStick,
			label: t("Memory"),
			value: `${(s.memory / 1048576).toFixed(1)} MB`,
		},
		{ icon: Clock3, label: t("Uptime"), value: duration(s.uptime) },
	];
	return (
		<>
			<section className="stats">
				{stats.map(({ icon: Icon, label, value }, i) => (
					<button
						type="button"
						className="card stat"
						key={label}
						disabled={i === 3}
						aria-pressed={i === 3 ? undefined : metric === i + 1}
						onClick={() => choose(i + 1)}
					>
						<Icon size={30} />
						<div>
							{label}
							<strong>{value}</strong>
						</div>
					</button>
				))}
			</section>
			{s.host && (
				<div className="host">
					<b>Host</b>
					<span>CPU {s.host.cpu.toFixed(1)}%</span>
					<span>
						RAM {(s.host.ram / 2 ** 30).toFixed(1)} /{" "}
						{(s.host.total / 2 ** 30).toFixed(1)} GiB
					</span>
					<span>Load {s.host.load.toFixed(2)}</span>
					<span>
						{s.host.disk
							? (s.host.disk[0] / 2 ** 30).toFixed(1) +
								" / " +
								(s.host.disk[1] / 2 ** 30).toFixed(1) +
								" GiB free"
							: "Disk unavailable"}
					</span>
				</div>
			)}
			<section className="card chart">
				<div className="bar graphbar">
					<h2>{t(labels[metric])}</h2>
					<div className="actions">
						{(s.role === "operator"
							? [60, 300, 86400, 604800, 2592000]
							: [60, 300]
						).map((t) => (
							<button
								type="button"
								key={t}
								aria-pressed={windowSize === t}
								onClick={() => range(t)}
							>
								{t === 86400
									? "24h"
									: t > 86400
										? `${t / 86400}d`
										: `${t / 60}m`}
							</button>
						))}
					</div>
				</div>
				{long && (
					<small>
						{error ||
							(rows.length
								? "Peak players and RAM · Average CPU · One sample per minute"
								: "No samples yet")}
					</small>
				)}
				<div className="plot">
					<div className="axis">
						{[4, 3, 2, 1, 0].map((n) => (
							<span key={n}>{Math.round((max * n) / 4)}</span>
						))}
					</div>
					<svg
						role="img"
						aria-label={t(labels[metric])}
						viewBox="0 0 1000 150"
						preserveAspectRatio="none"
					>
						{[0, 200, 400, 600, 800, 1000].map((x) => (
							<path key={x} d={`M${x} 5V145`} />
						))}
						{[5, 40, 75, 110, 145].map((y) => (
							<path key={y} d={`M0 ${y}H1000`} />
						))}
						{points.length === 1 && (
							<circle
								cx={points[0][0]}
								cy={points[0][1]}
								r="4"
								fill={colors[metric]}
							/>
						)}
						<polyline
							stroke={colors[metric]}
							points={points.map((p) => p.join(",")).join(" ")}
						/>
					</svg>
					<div className="times">
						{[5, 4, 3, 2, 1, 0].map((i) => (
							<span key={i}>
								{i ? `-${duration((i * windowSize) / 5).split(" ")[0]}` : "Now"}
							</span>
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
	const [history, remember] = useState<string[]>([]);
	const [cursor, seek] = useState(-1);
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
					{s.role === "operator" ? t("Live console") : t("Moderation feed")}
				</h2>
				<div className="actions">
					<small className="stream">
						{paused ? t("Paused") : t("Streaming")}
					</small>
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
					placeholder={t("Filter logs…")}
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
			{s.role === "operator" && (
				<form
					onSubmit={async (e) => {
						e.preventDefault();
						if (await send("command", cmd)) {
							remember([cmd, ...history].slice(0, 100));
							seek(-1);
							set("");
						}
					}}
				>
					<ChevronRight />
					<input
						aria-label="Command"
						onKeyDown={(e) => {
							if (e.key === "ArrowUp" || e.key === "ArrowDown") {
								e.preventDefault();
								const index = Math.max(
									-1,
									Math.min(
										history.length - 1,
										cursor + (e.key === "ArrowUp" ? 1 : -1),
									),
								);
								seek(index);
								set(history[index] ?? "");
							}
						}}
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
						{t("Send")}
					</button>
				</form>
			)}
		</section>
	);
}
