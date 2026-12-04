import * as assert from "assert";
import * as fs from "fs";
import { before } from "mocha";
import * as vscode from "vscode";

import type { Lsp } from "../lsp";
import { stripWhitespace, withFileEditor } from "./editor-utils";
import {
	internalApi,
	snapshotPath,
	testPath,
	waitLsp,
	withToml,
} from "./extension";

before(async () => {
	await waitLsp();

	// Check for an `air.toml` file that is not properly cleaned up as it would
	// interfere with tests
	const airTomlPath = testPath("air.toml");
	if (fs.existsSync(airTomlPath)) {
		console.log(
			"Deleting `air.toml` file that was not properly cleaned up",
		);
		fs.unlinkSync(airTomlPath);
	}

	// Same for a sync setting left disabled by a test. The test profile
	// persists global settings across runs.
	await vscode.workspace
		.getConfiguration("air")
		.update(
			"syncFileSettingsWithClient",
			undefined,
			vscode.ConfigurationTarget.Global,
		);
});

suite("Format Test Suite", () => {
	test("Format document with forward propagation of settings", async () => {
		await withFileEditor(snapshotPath("format.R"), async (editor, doc) => {
			const old = doc.getText();

			// To ensure something happens (e.g. add whitespace back)
			await stripWhitespace(editor, doc);

			assert.strictEqual(editor.options.insertSpaces, true);
			assert.strictEqual(editor.options.indentSize, 8);
			assert.strictEqual(editor.options.tabSize, 8);

			await vscode.commands.executeCommand(
				"editor.action.formatDocument",
			);
			await doc.save();

			assert.strictEqual(doc.getText(), old);
		});
	});

	test("Format `.Rprofile` as an R document", async () => {
		await withFileEditor(snapshotPath(".Rprofile"), async (editor, doc) => {
			assert.strictEqual(doc.languageId, "r");

			const old = doc.getText();

			await stripWhitespace(editor, doc);

			await vscode.commands.executeCommand(
				"editor.action.formatDocument",
			);
			await doc.save();

			assert.strictEqual(doc.getText(), old);
		});
	});

	test("Format `Rprofile.site` as an R document", async () => {
		await withFileEditor(
			snapshotPath("Rprofile.site"),
			async (editor, doc) => {
				assert.strictEqual(doc.languageId, "r");

				const old = doc.getText();

				await stripWhitespace(editor, doc);

				await vscode.commands.executeCommand(
					"editor.action.formatDocument",
				);
				await doc.save();

				assert.strictEqual(doc.getText(), old);
			},
		);
	});

	test("Format document with backward propagation of settings", async () => {
		const toml = `
[format]
indent-style = "tab"
indent-width = 6
`;
		await withToml(toml, async () => {
			await withFileEditor(
				snapshotPath("format-toml.R"),
				async (editor, doc) => {
					const old = doc.getText();

					// To ensure something happens (e.g. add whitespace back)
					await stripWhitespace(editor, doc);

					assert.strictEqual(editor.options.insertSpaces, false);
					assert.strictEqual(editor.options.indentSize, 6);
					assert.strictEqual(editor.options.tabSize, 8);

					await vscode.commands.executeCommand(
						"editor.action.formatDocument",
					);
					await doc.save();

					assert.strictEqual(doc.getText(), old);
				},
			);
		});
	});

	test("Settings sync does not backpropagate for Quarto / Markdown documents", async () => {
		const toml = `
[format]
indent-style = "tab"
`;

		const r = vscode.Uri.file(testPath("sync.R")).toString();
		const qmd = vscode.Uri.file(testPath("sync.qmd")).toString();

		await withToml(toml, async () => {
			// Open the R file, ignore its urls
			await synced(() => didOpen(r, "r"));

			// Open the Quarto doc. We get settings to use for the R file again,
			// but NOT settings to use for the Quarto doc.
			let urls = await synced(() => didOpen(qmd, "quarto"));
			assert.ok(urls.includes(r));
			assert.ok(!urls.includes(qmd));

			// Clean up
			urls = await synced(() => didClose(r));
			assert.ok(!urls.includes(r));
			await synced(() => didClose(qmd));
		});
	});

	test("Disabling settings sync clears synced settings", async () => {
		const toml = `
[format]
indent-style = "tab"
`;

		const r = vscode.Uri.file(testPath("clear.R")).toString();

		const config = vscode.workspace.getConfiguration("air");
		const key = "syncFileSettingsWithClient";
		const target = vscode.ConfigurationTarget.Global;

		await withToml(toml, async () => {
			// Open R file, ensure we get settings to set for it
			assert.ok((await synced(() => didOpen(r, "r"))).includes(r));

			try {
				// Set `syncFileSettingsWithClient` to `false`.
				// This triggers a clear of all settings.
				const urls = await synced(() =>
					config.update(key, false, target),
				);
				assert.deepStrictEqual(urls, []);
			} finally {
				// Reset to an unset value
				await synced(() => config.update(key, undefined, target));
			}

			// Clean up
			await synced(() => didClose(r));
		});
	});
});

// Runs `action` and returns the URLs of the settings sync it triggers
async function synced(action: () => Thenable<unknown>): Promise<string[]> {
	const lsp: Lsp = internalApi().ctx.lsp;
	const notified = lsp.waitForSettingsNotification();
	await action();
	return (await notified).file_settings.map((file) => file.url);
}

// Document notifications are sent straight to the server, bypassing the
// client's document tracking, so the documents don't need to exist
function didOpen(uri: string, languageId: string) {
	return internalApi()
		.ctx.lsp.getClient()
		.sendNotification("textDocument/didOpen", {
			textDocument: { uri, languageId, version: 0, text: "" },
		});
}

function didClose(uri: string) {
	return internalApi()
		.ctx.lsp.getClient()
		.sendNotification("textDocument/didClose", { textDocument: { uri } });
}
