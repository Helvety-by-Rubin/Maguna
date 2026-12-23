use crate::catalog::CatalogModel;
use crate::projects::Project;
use crate::tools::ToolCallRecord;
use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub role: String, // "user" | "assistant" | "system"
    pub content: String,
    /// Attached images as JPEG or PNG data URLs
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    pub reasoning: Option<String>,
    pub model_id: Option<String>,
    pub tokens_per_sec: Option<f64>,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallRecord>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub preset: String, // "chat" | "translate" | "qa" | "code"
    pub target_language: Option<String>,
    pub reasoning_effort: String, // "none" | "low" | "high"
    #[serde(default)]
    pub project_id: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub id: String,
    pub title: String,
    pub preset: String,
    pub updated_at: String,
    pub message_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub context_size: u32,
    pub gpu_backend: String, // "auto" | "cuda" | "vulkan" | "metal" | "cpu"
    pub theme: String,       // "system" | "light" | "dark"
    /// Missing in settings files from versions without the updater.
    #[serde(default = "enabled")]
    pub check_for_updates: bool,
}

fn enabled() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            context_size: 16_384,
            gpu_backend: "auto".to_string(),
            theme: "system".to_string(),
            check_for_updates: true,
        }
    }
}

pub struct Storage {
    data_dir: PathBuf,
    conversations_dir: PathBuf,
    lock: Mutex<()>,
}

impl Storage {
    pub fn new(app_data_dir: &Path) -> Self {
        let data_dir = app_data_dir.join("data");
        let conversations_dir = data_dir.join("conversations");
        let _ = fs::create_dir_all(&conversations_dir);
        Self {
            data_dir,
            conversations_dir,
            lock: Mutex::new(()),
        }
    }

    fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    fn custom_models_path(&self) -> PathBuf {
        self.data_dir.join("custom_models.json")
    }

    fn projects_path(&self) -> PathBuf {
        self.data_dir.join("projects.json")
    }

    fn conversation_path(&self, id: &str) -> PathBuf {
        self.conversations_dir.join(format!("{id}.json"))
    }

    pub fn load_settings(&self) -> AppSettings {
        let _g = self.lock.lock();
        fs::read_to_string(self.settings_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let _g = self.lock.lock();
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        fs::write(self.settings_path(), json).map_err(|e| format!("Failed to save settings: {e}"))
    }

    pub fn load_custom_models(&self) -> Vec<CatalogModel> {
        let _g = self.lock.lock();
        fs::read_to_string(self.custom_models_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_custom_models(&self, models: &[CatalogModel]) -> Result<(), String> {
        let _g = self.lock.lock();
        let json = serde_json::to_string_pretty(models)
            .map_err(|e| format!("Failed to serialize custom models: {e}"))?;
        fs::write(self.custom_models_path(), json)
            .map_err(|e| format!("Failed to save custom models: {e}"))
    }

    pub fn load_projects(&self) -> Vec<Project> {
        let _g = self.lock.lock();
        fs::read_to_string(self.projects_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_projects(&self, projects: &[Project]) -> Result<(), String> {
        let _g = self.lock.lock();
        let json = serde_json::to_string_pretty(projects)
            .map_err(|e| format!("Failed to serialize projects: {e}"))?;
        fs::write(self.projects_path(), json).map_err(|e| format!("Failed to save projects: {e}"))
    }

    pub fn list_conversations(&self) -> Vec<ConversationSummary> {
        let _g = self.lock.lock();
        let mut list = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.conversations_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(&path)
                    && let Ok(conv) = serde_json::from_str::<Conversation>(&raw)
                {
                    list.push(ConversationSummary {
                        id: conv.id,
                        title: conv.title,
                        preset: conv.preset,
                        updated_at: conv.updated_at,
                        message_count: conv.messages.len(),
                    });
                }
            }
        }
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list
    }

    pub fn create_conversation(
        &self,
        preset: &str,
        target_language: Option<String>,
        reasoning_effort: &str,
    ) -> Result<Conversation, String> {
        let now = Utc::now().to_rfc3339();
        let conv = Conversation {
            id: Uuid::new_v4().to_string(),
            title: "New conversation".to_string(),
            preset: preset.to_string(),
            target_language,
            reasoning_effort: reasoning_effort.to_string(),
            project_id: None,
            messages: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        };
        self.save_conversation(&conv)?;
        Ok(conv)
    }

    pub fn get_conversation(&self, id: &str) -> Result<Conversation, String> {
        let _g = self.lock.lock();
        let raw = fs::read_to_string(self.conversation_path(id))
            .map_err(|_| "Conversation not found".to_string())?;
        serde_json::from_str(&raw).map_err(|e| format!("Corrupt conversation file: {e}"))
    }

    pub fn save_conversation(&self, conv: &Conversation) -> Result<(), String> {
        let _g = self.lock.lock();
        let json = serde_json::to_string_pretty(conv)
            .map_err(|e| format!("Failed to serialize conversation: {e}"))?;
        fs::write(self.conversation_path(&conv.id), json)
            .map_err(|e| format!("Failed to save conversation: {e}"))
    }

    pub fn delete_conversation(&self, id: &str) -> Result<(), String> {
        let _g = self.lock.lock();
        let path = self.conversation_path(id);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Failed to delete conversation: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn older_settings_files_keep_their_values() {
        let old = r#"{"contextSize":8192,"gpuBackend":"cpu","theme":"dark","lastModelId":null}"#;
        let settings: AppSettings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.context_size, 8_192);
        assert!(settings.check_for_updates);
    }

    #[test]
    fn storage_roundtrip_conversations_and_settings() {
        let dir = tempdir().unwrap();
        let storage = Storage::new(dir.path());

        let mut settings = storage.load_settings();
        assert_eq!(settings.context_size, 16_384);
        settings.context_size = 8_192;
        storage.save_settings(&settings).unwrap();
        assert_eq!(storage.load_settings().context_size, 8_192);

        let conv = storage
            .create_conversation("translate", Some("German".into()), "none")
            .unwrap();
        assert_eq!(storage.list_conversations().len(), 1);
        let loaded = storage.get_conversation(&conv.id).unwrap();
        assert_eq!(loaded.target_language.as_deref(), Some("German"));

        storage.delete_conversation(&conv.id).unwrap();
        assert!(storage.list_conversations().is_empty());
    }
}
