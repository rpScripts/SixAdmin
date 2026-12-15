import { t } from "./language";
import { useState, type CSSProperties } from "react";
import { Palette, Check, RotateCcw } from "lucide-react";
import type { Panel, Theme } from "./model";

const fonts = {
	inter: "Inter, system-ui, sans-serif",
	system: "system-ui, sans-serif",
	mono: "ui-monospace, Consolas, monospace",
	serif: "Georgia, serif",
};
const defaults: Theme = { accent: "#02fdfe", font: "system", size: 14 };
const presets = [
	["Cyan", defaults.accent],
	["Ember", "#ff8426"],
	["Mint", "#66e2bf"],
	["Sky", "#72c6ff"],
	["Lilac", "#bf9aff"],
	["Rose", "#ff91ae"],
	["Gold", "#ffd15c"],
];
export function themeStyle(t: Theme) {
	return {
		"--accent": t.accent,
		"--scale": t.size / 14,
		fontFamily: fonts[t.font],
		fontSize: t.size,
	} as CSSProperties;
}
function bright(hex: string) {
	const linear = [1, 3, 5].map((i) => {
		const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2] >= 0.24;
}
export function Appearance({ s, send }: Panel) {
	const [draft, set] = useState(s.appearance);
	const [saved, report] = useState(false);
	const changed =
		draft.font !== s.appearance.font ||
		draft.accent !== s.appearance.accent ||
		draft.size !== s.appearance.size;
	const valid = bright(draft.accent);
	function edit(p: Partial<Theme>) {
		report(false);
		set({ ...draft, ...p });
	}
	return (
		<section className="card list">
			<h2>
				<Palette />
				{t("Appearance")}
			</h2>
			<p>
				Applies to everyone signed in to this server. Preview your changes
				before saving.
			</p>
			<div className="theme-grid">
				<div className="theme-controls">
					<fieldset>
						<legend>Accent color</legend>
						<div className="actions">
							{presets.map(([label, hex]) => (
								<button
									key={hex}
									type="button"
									className="swatch"
									aria-label={label}
									title={label}
									aria-pressed={draft.accent === hex}
									style={{ backgroundColor: hex }}
									onClick={() => edit({ accent: hex })}
								>
									{draft.accent === hex && <Check size={18} />}
								</button>
							))}
							<label className="picker">
								<input
									type="color"
									aria-label="Custom accent"
									value={draft.accent}
									onChange={(e) => edit({ accent: e.target.value })}
								/>
								{draft.accent.toUpperCase()}
							</label>
						</div>
						{!valid && (
							<p role="alert" className="warn">
								Choose a lighter accent for readable buttons.
							</p>
						)}
					</fieldset>
					<div className="actions">
						<label>
							{t("Typeface")}{" "}
							<select
								value={draft.font}
								onChange={(e) =>
									edit({ font: e.target.value as Theme["font"] })
								}
							>
								<option value="inter">Inter</option>
								<option value="system">System</option>
								<option value="mono">Monospace</option>
								<option value="serif">Serif</option>
							</select>
						</label>
						<label>
							{t("Text size")}{" "}
							<select
								value={draft.size}
								onChange={(e) => edit({ size: Number(e.target.value) })}
							>
								{[13, 14, 15, 16, 17].map((n) => (
									<option key={n} value={n}>
										{n} px
									</option>
								))}
							</select>
						</label>
					</div>
				</div>
				<div className="theme-example" style={themeStyle(draft)}>
					<small>Live preview</small>
					<strong>{s.name || "SixM"}</strong>
					<span>
						{s.online ?? s.players.length} players · {s.status}
					</span>
					<b>{t("Overview")}</b>
				</div>
			</div>
			<div className="actions">
				<button
					className="primary"
					type="button"
					disabled={!valid || !changed}
					onClick={async () =>
						report(await send("appearance", JSON.stringify(draft)))
					}
				>
					{t("Save appearance")}
				</button>
				<button type="button" onClick={() => edit(defaults)}>
					<RotateCcw size={16} />
					{t("Defaults")}
				</button>
				{changed && (
					<button type="button" onClick={() => edit(s.appearance)}>
						Discard
					</button>
				)}
				<span className="good" role="status">
					{saved && !changed && "Saved for this server."}
				</span>
			</div>
		</section>
	);
}
