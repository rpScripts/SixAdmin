import { german, t } from "./language";
import { useState } from "react";
import { ShieldCheck } from "lucide-react";

type Account = { account: string; username: string };
export function ClaimServer() {
	const [code, setCode] = useState("");
	const [story, setStory] = useState(false);
	const [preview, setPreview] = useState<Account>();
	const [busy, setBusy] = useState(false);
	const [status, setStatus] = useState("");
	async function check() {
		setBusy(true);
		setStatus("");
		try {
			const r = await fetch("/api/claim", {
				method: "POST",
				headers: { "Content-Type": "application/json", "X-SixAdmin": "1" },
				body: JSON.stringify({ code, story, confirm: preview?.account }),
			});
			if (!r.ok) {
				const errors: Record<number, string> = {
					409: "Already claimed or account changed. Check My servers on SixM.cc.",
					410: "Expired code or wrong server. Check the listing and get a new code.",
					422: "Check sixm-server.key, its file permissions and the default key path.",
					429: "Too many attempts. Try again in a minute.",
					503: "Start your server and wait for a fresh public listing before retrying.",
				};
				setStatus(
					errors[r.status] ?? "Could not verify the server. Try again.",
				);
				return;
			}
			const data = await r.json();
			if (preview && data.verified) {
				setStatus(
					"Verified. Open Account → My servers on SixM.cc to manage this server.",
				);
				setCode("");
				setPreview(undefined);
			} else if (data.account) setPreview(data);
			else setStatus("Unexpected response from SixM.cc.");
		} catch {
			setStatus("SixM.cc is unavailable. Try again.");
		} finally {
			setBusy(false);
		}
	}
	return (
		<section className="card list">
			<h2>
				<ShieldCheck />
				{t("Claim server")}
			</h2>
			<p>
				{german ? "Öffne den Server auf " : "Find this server on "}
				<a
					href={
						german ? "https://sixm.cc/de/server/" : "https://sixm.cc/servers/"
					}
					target="_blank"
					rel="noreferrer"
				>
					SixM.cc ↗
				</a>
				{german
					? " und wähle „Server beanspruchen“. Verwende nur einen Code aus deinem eigenen Konto."
					: ", expand its listing and choose Claim server. Only use a code from your own account."}
			</p>
			<div className="fields">
				<label>
					{t("Verification code")}
					<input
						autoComplete="off"
						disabled={busy}
						value={code}
						maxLength={32}
						onChange={(e) => {
							setCode(e.target.value.trim());
							setPreview(undefined);
							setStatus("");
						}}
					/>
				</label>
				<label>
					{t("Listing")}
					<select
						disabled={busy}
						value={story ? "story" : "main"}
						onChange={(e) => {
							setStory(e.target.value === "story");
							setPreview(undefined);
							setStatus("");
						}}
					>
						<option value="main">{t("Main server")}</option>
						<option value="story">{t("Separate story listing")}</option>
					</select>
				</label>
			</div>
			{preview && (
				<p style={{ overflowWrap: "anywhere" }}>
					{german ? "Server verknüpfen mit " : "Link this server to "}
					<strong>{preview.username}</strong>
					{german
						? "? Prüfe vor dem Signieren deine SixM-ID."
						: "? Check your SixM ID before signing."}
					<br />
					{preview.account}
				</p>
			)}
			<div className="actions">
				<button
					className="primary"
					type="button"
					disabled={busy || !/^[a-f0-9]{32}$/.test(code)}
					onClick={check}
				>
					{t(
						busy ? "Checking…" : preview ? "Confirm and sign" : "Check account",
					)}
				</button>
			</div>
			<p role="status">{t(status)}</p>
		</section>
	);
}
