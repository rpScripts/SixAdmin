import { t } from "./language";
import { useEffect, useRef, useState } from "react";
export type Question = {
	title: string;
	description: string;
	action: string;
	field?: string;
	initial?: string;
	limit?: number;
	danger?: boolean;
	number?: boolean;
	delay?: boolean;
};
export type Ask = (options: Question) => Promise<string | null>;

export function useQuestion() {
	const [question, set] = useState<
		(Question & { finish: (v: string | null) => void }) | null
	>(null);
	const ref = useRef<HTMLDialogElement>(null);
	useEffect(() => {
		if (question) ref.current?.showModal();
	}, [question]);
	const ask: Ask = (options) =>
		new Promise((resolve) => set({ ...options, finish: resolve }));
	function close(value: string | null) {
		ref.current?.close();
		question?.finish(value);
		set(null);
	}
	const dialog = question && (
		<dialog
			ref={ref}
			aria-labelledby="modal-heading"
			onCancel={(e) => {
				e.preventDefault();
				close(null);
			}}
		>
			<form
				className="question"
				onSubmit={(e) => {
					e.preventDefault();
					close(String(new FormData(e.currentTarget).get("answer") ?? ""));
				}}
			>
				<h2 id="modal-heading">{question.title}</h2>
				<p>{question.description}</p>
				{question.field && (
					<label>
						{question.field}
						<input
							name="answer"
							defaultValue={question.initial ?? ""}
							type={question.number ? "number" : "text"}
							required={question.number}
							min={question.delay ? 0 : 1}
							max={question.delay ? 86400 : undefined}
							maxLength={question.limit ?? 160}
						/>
					</label>
				)}
				<div className="actions">
					<button type="button" onClick={() => close(null)}>
						{t("Cancel")}
					</button>
					<button
						type="submit"
						className={question.danger ? "destructive" : "primary"}
					>
						{question.action}
					</button>
				</div>
			</form>
		</dialog>
	);
	return { ask, dialog };
}
