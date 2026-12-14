import { t } from "./language";
import { useState } from "react";
import { CalendarClock, Archive, ShieldCheck, RotateCcw } from "lucide-react";
import type { Panel } from "./model";

export function Backups({ s, ask, send }: Panel) {
	const [time, edit] = useState(s.backup_time ?? "03:00");
	const [keep, retain] = useState(s.backup_keep);
	const [pending, busy] = useState(false);
	const [notice, report] = useState("");
	const stopped = ["Stopped", "Failed"].includes(s.status);
	const blocked = pending || !stopped;
	async function run(kind: "backup" | "verify" | "restore", id = "") {
		if (
			kind === "restore" &&
			(await ask({
				title: `Restore snapshot ${id.slice(0, 8)}?`,
				description:
					"This replaces the managed files, including resources, databases, admins and bans. A verified safety snapshot of the current files is created first. SixM will stay stopped.",
				danger: true,
				action: "Restore files",
			})) === null
		)
			return;
		busy(true);
		report("");
		const ok = await send(kind, id);
		busy(false);
		if (ok)
			report(
				{
					backup: "Snapshot created and verified.",
					verify: `Checksums verified for ${id.slice(0, 8)}.`,
					restore:
						"Restored and verified. Review the settings before starting SixM.",
				}[kind],
			);
	}
	return (
		<>
			<section className="card list">
				<h2>
					<CalendarClock />
					{t("Daily backup")}
					<small>{s.backup_time ? t("Enabled") : t("Off")}</small>
				</h2>
				<p>
					Keep SixAdmin open. Running servers warn players up to a minute ahead,
					stop for the snapshot and restart. Stopped servers stay offline.
				</p>
				<form
					className="schedule"
					onSubmit={async (e) => {
						e.preventDefault();
						if (
							(await ask({
								title: "Schedule daily backup?",
								description:
									"A running server will restart at " +
									time +
									" UTC. " +
									(keep
										? "After a verified backup, older automatic snapshots beyond the latest " +
											keep +
											" will be deleted."
										: "All snapshots will be kept."),
								action: "Save schedule",
								danger: true,
							})) !== null
						)
							await send("backup_schedule", time + "/" + keep);
					}}
				>
					<label>
						{t("Time (UTC)")}{" "}
						<input
							aria-label="Daily backup time UTC"
							type="time"
							required
							value={time}
							onChange={(e) => edit(e.target.value)}
						/>
					</label>
					<label>
						{t("Automatic snapshots")}{" "}
						<select
							value={keep}
							onChange={(e) => retain(Number(e.target.value))}
						>
							{[0, 7, 14, 30].map((n) => (
								<option key={n} value={n}>
									{n ? "Keep latest " + n : "Keep all"}
								</option>
							))}
						</select>
					</label>
					<button
						className="primary"
						type="submit"
						disabled={
							pending || (time === s.backup_time && keep === s.backup_keep)
						}
					>
						{s.backup_time ? "Save schedule" : "Enable daily backup"}
					</button>
					{s.backup_time && (
						<button type="button" onClick={() => send("backup_schedule", "")}>
							{t("Disable")}
						</button>
					)}
				</form>
				{s.backup_next && (
					<div className="upcoming">
						Next · {new Date(s.backup_next * 1000).toLocaleString()} local ·{" "}
						{s.backup_keep ? "Keep latest " + s.backup_keep : "Keep all"}
					</div>
				)}
			</section>
			<section className="card list">
				<h2>
					<Archive />
					{t("Offline snapshots")}
				</h2>
				<p>
					Includes the default configuration, access lists, character names,
					resources and data. Server identity keys and the SixAdmin database are
					excluded.
				</p>
				<p>
					Stored locally in .sixadmin-backups. Keep a separate copy on another
					device. Only restore trusted snapshots.
				</p>
				<div className="actions">
					<button
						type="button"
						className="primary"
						disabled={blocked}
						onClick={() => run("backup")}
					>
						{t("Create snapshot")}
					</button>
					{!stopped && (
						<small>Stop SixM to create, verify or restore a snapshot.</small>
					)}
				</div>
				<div role="status" className="good">
					{pending ? "Checking files. Keep SixAdmin open…" : notice}
				</div>
			</section>
			<section className="card list">
				<h2>
					{t("Recovery points")}
					<small>{s.backups.length} total</small>
				</h2>
				{!s.backups.length && <p>No snapshots yet.</p>}
				{s.backups.map((b) => (
					<div key={b.id} className="row">
						<div>
							<b>
								{new Date(b.at * 1000).toLocaleString()}{" "}
								{b.safety ? "· Pre-restore" : b.automatic ? "· Automatic" : ""}
							</b>
							<small>
								{b.id.slice(0, 8)} · {b.files} files ·{" "}
								{(b.bytes / 1048576).toFixed(2)} MB
							</small>
						</div>
						<div className="actions">
							<button
								type="button"
								disabled={blocked}
								onClick={() => run("verify", b.id)}
							>
								<ShieldCheck />
								{t("Verify")}
							</button>
							<button
								type="button"
								disabled={blocked}
								onClick={() => run("restore", b.id)}
							>
								<RotateCcw />
								{t("Restore")}
							</button>
						</div>
					</div>
				))}
			</section>
		</>
	);
}
