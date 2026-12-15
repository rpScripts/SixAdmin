import { t } from "./language";
import { useState } from "react";
import { CalendarClock, History, Clock3 } from "lucide-react";
import { duration, type Panel } from "./model";

export function Operations({ s, send, ask }: Panel) {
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
					{t("Daily restart")}{" "}
					<small className={s.daily ? "good" : ""}>
						{s.daily ? t("Enabled") : t("Disabled")}
					</small>
				</h2>
				<p>
					Enter up to 12 UTC times separated by commas. Warnings begin 30
					minutes ahead. Missed runs are skipped.
				</p>
				<label className="check">
					<input
						type="checkbox"
						checked={s.auto_update}
						disabled={s.updating}
						onChange={async (e) => {
							const enable = e.target.checked;
							if (
								enable &&
								(await ask({
									title: "Enable automatic SixM updates?",
									description:
										"At each daily restart, SixM will install a newer compatible signed build if available. SixM keeps the previous build. This setting stays on even if you pause the schedule.",
									action: "Enable updates",
								})) === null
							)
								return;
							await send("auto_update", enable ? "on" : "off");
						}}
					/>
					Install signed SixM updates at daily restarts
				</label>
				{s.auto_update && !s.daily && (
					<p>Enable a daily restart below to run automatic updates.</p>
				)}
				<label className="check">
					<input
						type="checkbox"
						checked={s.watchdog}
						onChange={(e) => send("watchdog", e.target.checked ? "on" : "off")}
					/>
					Restart after 90 seconds without a valid status reply (up to three
					retries)
				</label>
				<label className="check">
					<input
						type="checkbox"
						checked={s.cleanup}
						onChange={async (e) => {
							const enable = e.target.checked;
							if (
								enable &&
								(await ask({
									title: "Remove inactive profiles?",
									description:
										"While stopped, delete profiles and sessions after 180 inactive days. Notes and warnings protect profiles. A verified local database copy is kept before each cleanup.",
									action: "Enable cleanup",
									danger: true,
								})) === null
							)
								return;
							await send("cleanup", enable ? "on" : "off");
						}}
					/>
					Clean inactive profiles after 180 days while offline
				</label>
				<form
					className="schedule"
					onSubmit={async (e) => {
						e.preventDefault();
						await send(
							"schedule",
							time
								.split(",")
								.map((t) => t.trim())
								.join(","),
						);
					}}
				>
					<label>
						{t("Time (UTC)")}{" "}
						<input
							aria-label="Daily restart time UTC"
							placeholder="04:00,16:30"
							required
							value={time}
							onChange={(e) => edit(e.target.value)}
						/>
					</label>
					<button className="primary" type="submit" disabled={s.daily === time}>
						{s.daily ? t("Save time") : t("Enable daily restart")}
					</button>
					{s.daily && (
						<button type="button" onClick={() => send("schedule", "")}>
							{t("Disable")}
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
					{t("Activity log")}
					<small>{t("Latest 100 events")}</small>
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
				{results.length === 0 && <p>{t("No events to show.")}</p>}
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
