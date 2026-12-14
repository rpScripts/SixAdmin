import { useState } from "react";
import { CalendarClock, History, Clock3 } from "lucide-react";
import { duration, type Panel } from "./model";

export function Operations({ s, send }: Panel) {
	const [time, edit] = useState(s.daily ?? "04:00");
	const [query, filter] = useState("");
	const results = s.audit.filter(([, , actor, action, result]) =>
		[actor, action, result]
			.join(" ")
			.toLowerCase()
			.includes(query.toLowerCase()),
	);
	return (
		<>
			<section className="card list">
				<h2>
					<CalendarClock />
					Daily restart{" "}
					<small className={s.daily ? "good" : ""}>
						{s.daily ? "Enabled" : "Disabled"}
					</small>
				</h2>
				<p>
					Players get a chat warning up to 60 seconds before restart. Missed
					runs are skipped. The server stays on its current build.
				</p>
				<form
					className="schedule"
					onSubmit={async (e) => {
						e.preventDefault();
						await send("schedule", time);
					}}
				>
					<label>
						Time (UTC){" "}
						<input
							aria-label="Daily restart time UTC"
							type="time"
							required
							value={time}
							onChange={(e) => edit(e.target.value)}
						/>
					</label>
					<button className="primary" type="submit" disabled={s.daily === time}>
						{s.daily ? "Save time" : "Enable daily restart"}
					</button>
					{s.daily && (
						<button type="button" onClick={() => send("schedule", "")}>
							Disable
						</button>
					)}
				</form>
				{s.next && (
					<div className="upcoming">
						<Clock3 size={17} /> {s.daily} UTC · Next in{" "}
						{duration(Math.max(0, s.next - Math.floor(Date.now() / 1000)))} ·{" "}
						{new Date(s.next * 1000).toLocaleString()} local
					</div>
				)}
			</section>
			<section className="card list">
				<h2>
					<History />
					Activity log <small>Latest 100 events</small>
				</h2>
				<input
					aria-label="Filter activity"
					placeholder="Filter by operator, action or result…"
					value={query}
					onChange={(e) => filter(e.target.value)}
				/>
				<p>
					Accepted means the panel accepted the request. Check the console for
					the server response.
				</p>
				{results.length === 0 && <p>No events to show.</p>}
				{results.map(([id, at, name, action, result]) => (
					<div className="event" key={id}>
						<time>{new Date(at * 1000).toLocaleString()}</time>
						<span>{name}</span>
						<b>{action}</b>
						<span
							className={
								["Rejected", "Crash", "Failed", "Skipped"].includes(result)
									? "warn"
									: "good"
							}
						>
							{result}
						</span>
					</div>
				))}
			</section>
		</>
	);
}
