use tower_lsp::lsp_types::notification::Notification;
use url::Url;
use workspace::source_language::SourceLanguage;

use crate::documents::Document;
use crate::main_loop::LspState;
use crate::state::WorldState;
use crate::workspaces::WorkspaceSettings;

#[derive(serde::Serialize, serde::Deserialize)]
struct SyncFileSettingsParams {
    /// Settings for all open documents
    file_settings: Vec<FileSettings>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct FileSettings {
    url: String,
    format: FileFormatSettings,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct FileFormatSettings {
    pub indent_style: settings::IndentStyle,
    pub indent_width: settings::IndentWidth,
    pub line_width: settings::LineWidth,
}

impl Notification for SyncFileSettingsParams {
    type Params = SyncFileSettingsParams;
    const METHOD: &'static str = "air/syncFileSettings";
}

impl FileFormatSettings {
    // The interior types we care about sending to the client are all `Copy`
    // and extremely cheap to duplicate, but `FormatSettings` itself is not,
    // so we make sure to take a reference here.
    fn from_format_settings(settings: &workspace::settings::FormatSettings) -> Self {
        Self {
            indent_style: settings.indent_style,
            indent_width: settings.indent_width,
            line_width: settings.line_width,
        }
    }
}

pub(crate) enum SyncFileSettingsAction<'a> {
    Update(&'a WorldState),
    Clear,
}

impl LspState {
    pub(crate) async fn sync_file_settings(&self, action: SyncFileSettingsAction<'_>) {
        let file_settings = match action {
            SyncFileSettingsAction::Update(state) => {
                tracing::trace!("Sending sync file settings notification to update settings");
                state
                    .documents
                    .iter()
                    .filter_map(|(url, doc)| {
                        // We only backpropagate for R files. Air's settings
                        // don't apply to Markdown documents.
                        if !is_r_document(url, doc) {
                            return None;
                        }
                        match self.workspace_settings_resolver.settings_for_url(url) {
                            // There is a TOML to backpropagate
                            WorkspaceSettings::Toml(settings) => Some(FileSettings {
                                url: url.to_string(),
                                format: FileFormatSettings::from_format_settings(&settings.format),
                            }),
                            // There is no TOML. Let the IDE use its own settings.
                            WorkspaceSettings::Default(_) => None,
                        }
                    })
                    .collect()
            }
            SyncFileSettingsAction::Clear => {
                tracing::trace!("Sending sync file settings notification to clear settings");
                Vec::new()
            }
        };

        let params = SyncFileSettingsParams { file_settings };

        self.client
            .send_notification::<SyncFileSettingsParams>(params)
            .await;
    }
}

fn is_r_document(url: &Url, doc: &Document) -> bool {
    let language = if url.scheme() == "file" {
        url.to_file_path()
            .ok()
            .and_then(|path| SourceLanguage::from_path(&path))
    } else {
        doc.language_id().source_language()
    };
    language == Some(SourceLanguage::R)
}
