import { useState } from "react";
import { Archive, ShieldCheck, RotateCcw } from "lucide-react";
import type { Panel } from "./model";

export function Backups({ s, ask, send }: Panel) {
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
					<Archive />
					Offline snapshots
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
						Create snapshot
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
					Recovery points <small>{s.backups.length} total</small>
				</h2>
				{!s.backups.length && <p>No snapshots yet.</p>}
				{s.backups.map((b) => (
					<div key={b.id} className="row">
						<div>
							<b>
								{new Date(b.at * 1000).toLocaleString()}{" "}
								{b.safety ? "· Pre-restore" : ""}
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
								Verify
							</button>
							<button
								type="button"
								disabled={blocked}
								onClick={() => run("restore", b.id)}
							>
								<RotateCcw />
								Restore
							</button>
						</div>
					</div>
				))}
			</section>
		</>
	);
}
