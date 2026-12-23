import { useState } from "react";
import { t } from "./language";
import type { Panel, Snapshot } from "./model";

export function available(s: Snapshot) {
	return (
		s.release?.package && s.build != null && (s.release.latest ?? 0) > s.build
	);
}
export function Updates({ s, send, ask }: Panel) {
	const [p, set] = useState(s.plan);
	const [saved, mark] = useState(false);
	const r = s.release;
	function patch(changes: Partial<typeof p>) {
		mark(false);
		set({ ...p, ...changes });
	}
	return (
		<>
			<section className="card list">
				<h2>
					SixM · {t("Installed")} {s.build ?? "—"} · {t("Published")}{" "}
					{r.latest ?? "—"}
				</h2>
				<p role="status">
					{t(
						r.checking
							? "Checking…"
							: r.error
								? "Release check failed"
								: !r.checked
									? "Not checked"
									: available(s)
										? "Update available"
										: !r.package
											? "No server package for this platform"
											: s.build == null
												? "Installed build unknown"
												: "Up to date",
					)}{" "}
					{r.checked > 0 && new Date(r.checked * 1000).toLocaleString()}
				</p>
				<div className="actions">
					<button
						type="button"
						disabled={r.checking || Date.now() / 1000 - r.checked < 15}
						onClick={() => send("check_update")}
					>
						{t("Check without restart")}
					</button>
					{s.updating ? (
						<button type="button" onClick={() => send("cancel_update")}>
							{t("Cancel update")}
						</button>
					) : (
						<button
							type="button"
							disabled={s.status !== "Running" || !!s.restart}
							onClick={async () => {
								if (
									(await ask({
										title: t("Check and restart?"),
										description: t(
											"SixM disconnects players after 30 seconds, even when current. Only signed releases are installed.",
										),
										action: t("Check and restart"),
									})) !== null
								)
									await send("update");
							}}
						>
							{t("Check and restart")}
						</button>
					)}
					<a
						href="https://git.gtahub.st/FasterMP/FasterMP/src/branch/main/docs/UPDATES.md"
						target="_blank"
						rel="noreferrer"
					>
						{t("Release notes")}
					</a>
				</div>
			</section>
			<section className="card list">
				<h2>{t("Weekly updates")}</h2>
				<label className="check">
					<input
						type="checkbox"
						checked={p.notify}
						onChange={(e) => patch({ notify: e.target.checked })}
					/>
					{t("Check hourly and notify in sidebar")}
				</label>
				<label className="check">
					<input
						type="checkbox"
						checked={!!p.time}
						onChange={(e) =>
							patch({
								time: e.target.checked ? "04:00" : "",
								days: p.days.length ? p.days : [0],
							})
						}
					/>
					{t("Install newer server builds automatically")}
				</label>
				{p.time && (
					<>
						<label>
							UTC
							<input
								type="time"
								value={p.time}
								onChange={(e) => patch({ time: e.target.value })}
							/>
						</label>
						<div className="actions">
							{Array.from({ length: 7 }, (_, i) => (
								<button
									type="button"
									key={i.toString()}
									aria-pressed={p.days.includes(i)}
									className={p.days.includes(i) ? "primary" : ""}
									onClick={() =>
										patch({
											days: p.days.includes(i)
												? p.days.filter((v) => v !== i)
												: [...p.days, i],
										})
									}
								>
									{new Date(2024, 0, i + 1).toLocaleDateString(undefined, {
										weekday: "short",
									})}
								</button>
							))}
						</div>
						<label className="check">
							<input
								type="checkbox"
								checked={p.empty}
								onChange={(e) => patch({ empty: e.target.checked })}
							/>
							{t("Wait for an empty server until midnight UTC")}
						</label>
						<small>
							{t(
								"Checks every five minutes from the scheduled time until restart or midnight UTC.",
							)}
						</small>
						{s.auto_update && (
							<p role="alert">
								{t(
									"Daily restart updates are also enabled in Operations and run independently.",
								)}
							</p>
						)}
					</>
				)}
				<div className="actions">
					<button
						type="button"
						disabled={!!p.time && !p.days.length}
						onClick={async () => mark(await send("plan", JSON.stringify(p)))}
					>
						{t("Save schedule")}
					</button>
					{saved && <small>{t("Saved")}</small>}
				</div>
			</section>
			<section className="card list">
				<h2>{t("Update log")}</h2>
				{!s.update_log.length && <p>{t("No records found.")}</p>}
				{s.update_log
					.slice()
					.reverse()
					.map(([id, line]) => (
						<div className="record" key={id}>
							{line}
						</div>
					))}
			</section>
		</>
	);
}
export function Chat({ s, send, ask }: Panel) {
	const [q, set] = useState("");
	const rows = s.chat
		.filter(([, line]) => line.toLowerCase().includes(q.toLowerCase()))
		.reverse();
	return (
		<section className="card list">
			<h2>
				{t("Live chat")} · {rows.length}
			</h2>
			<input
				aria-label={t("Search chat")}
				placeholder={t("Search chat")}
				value={q}
				onChange={(e) => set(e.target.value)}
			/>
			{!rows.length && <p>{t("No records found.")}</p>}
			{rows.map(([id, line]) => {
				const text = line.split("[chat] ").slice(1).join("[chat] ");
				const matches = s.players.filter(
					(p) =>
						text.startsWith(p.name + ": ") ||
						text.startsWith(p.name + " (near, "),
				);
				const p = matches.length === 1 ? matches[0] : null;
				return (
					<div key={id} className="row">
						<span>{line}</span>
						{p && (
							<div className="actions">
								{["kick", "ban"].map((v) => (
									<button
										type="button"
										key={v}
										onClick={async () => {
											const reason = await ask({
												title: v + " · #" + p.id + " " + p.name,
												description: t(
													"Matched by display name. Verify the current player before acting.",
												),
												field: t("Reason (optional)"),
												danger: true,
												action: v,
											});
											if (reason !== null)
												await send(
													"command",
													v + " #" + p.id + " " + reason,
													p.key,
												);
										}}
									>
										{v}
									</button>
								))}
							</div>
						)}
					</div>
				);
			})}
		</section>
	);
}
export function Admins({ s, send, ask }: Panel) {
	const live = s.status === "Running";
	return (
		<section className="card list">
			<h2>admins.txt · {s.admins.length}</h2>
			{s.admins.map((key) => (
				<div className="row" key={key}>
					<code>{key}</code>
					<button
						type="button"
						disabled={!live}
						onClick={async () => {
							if (
								(await ask({
									title: t("Revoke admin"),
									description: key,
									danger: true,
									action: t("Revoke admin"),
								})) !== null
							)
								await send("admin_revoke", "", key);
						}}
					>
						{t("Revoke admin")}
					</button>
				</div>
			))}
			<h3>{t("Grant admin")}</h3>
			{s.players.map((p) => (
				<div key={p.id} className="row">
					#{p.id} {p.name}
					<button
						type="button"
						onClick={async () => {
							if (
								(await ask({
									title: t("Grant admin"),
									description: p.name + " · " + p.key,
									action: t("Grant admin"),
								})) !== null
							)
								await send("admin_add", "", p.id + ":" + p.key);
						}}
					>
						{t("Grant admin")}
					</button>
				</div>
			))}
			<button
				type="button"
				disabled={!live}
				onClick={async () => {
					const id = await ask({
						title: t("Grant admin"),
						description: "Fluxer",
						field: "Fluxer ID",
						action: t("Grant admin"),
					});
					if (id) await send("admin_fluxer", "", "fluxer:" + id.trim());
				}}
			>
				+ Fluxer ID
			</button>
		</section>
	);
}
