use crate::projects::{resolve_scoped_path, strip_verbatim_prefix};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    "__pycache__",
    ".venv",
    "venv",
    ".turbo",
];

const MAX_READ_BYTES: usize = 32_000;
const MAX_OUTPUT_CHARS: usize = 12_000;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolApprovalRequest {
    pub request_id: String,
    pub conversation_id: String,
    pub tool_name: String,
    pub summary: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRecord {
    pub id: String,
    pub name: String,
    pub arguments: String,
    pub output: String,
    pub status: String, // "running" | "done" | "rejected" | "error"
}

pub struct ApprovalManager {
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<bool>>>>,
}

impl ApprovalManager {
    pub fn new() -> Self {
        Self {
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn request(
        &self,
        app: &AppHandle,
        conversation_id: &str,
        tool_name: &str,
        summary: String,
        detail: String,
        cancel_token: &CancellationToken,
    ) -> bool {
        let request_id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(request_id.clone(), tx);

        let _ = app.emit(
            "tool:approval_request",
            ToolApprovalRequest {
                request_id: request_id.clone(),
                conversation_id: conversation_id.to_string(),
                tool_name: tool_name.to_string(),
                summary,
                detail,
            },
        );

        let approved = tokio::select! {
            _ = cancel_token.cancelled() => false,
            res = rx => res.unwrap_or(false),
        };

        self.pending.lock().remove(&request_id);
        approved
    }

    pub fn resolve(&self, request_id: &str, approved: bool) -> bool {
        if let Some(tx) = self.pending.lock().remove(request_id) {
            let _ = tx.send(approved);
            true
        } else {
            false
        }
    }

    pub fn reject_all(&self) {
        let drained: Vec<_> = self.pending.lock().drain().collect();
        for (_, tx) in drained {
            let _ = tx.send(false);
        }
    }
}

pub fn openai_tool_definitions() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "list_directory",
                "description": "List files and folders inside an allowed project directory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "Relative path from the project root (use '.' for root) or absolute path inside the project."
                        }
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a text file inside the project. Optionally specify 1-based start_line and end_line.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to the file inside the project." },
                        "start_line": { "type": "integer", "description": "Optional 1-based starting line." },
                        "end_line": { "type": "integer", "description": "Optional 1-based ending line (inclusive)." }
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_files",
                "description": "Search for a text substring (case-insensitive) across files inside the project.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Text to search for." },
                        "path": { "type": "string", "description": "Optional subfolder to scope search (defaults to all project roots)." }
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "find_files",
                "description": "Find files whose path or name contains a substring inside the project.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string", "description": "Filename or path substring to match (case-insensitive)." },
                        "path": { "type": "string", "description": "Optional subfolder to scope search." }
                    },
                    "required": ["pattern"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a file inside the project. Requires user approval.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to create or overwrite inside the project." },
                        "content": { "type": "string", "description": "Full file contents to write." }
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace an exact text snippet inside an existing file in the project. Requires user approval.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Path to the file inside the project." },
                        "target": { "type": "string", "description": "Exact existing text to replace." },
                        "replacement": { "type": "string", "description": "New text to insert in place of target." }
                    },
                    "required": ["path", "target", "replacement"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Run a shell command inside an allowed project directory (e.g. build, test, git status). Requires user approval.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command to execute." },
                        "cwd": { "type": "string", "description": "Optional working directory inside the project (defaults to first project root)." }
                    },
                    "required": ["command"]
                }
            }
        }
    ])
}

pub async fn execute_tool(
    app: &AppHandle,
    approvals: &ApprovalManager,
    conversation_id: &str,
    roots: &[String],
    tool_name: &str,
    raw_args: &str,
    cancel_token: &CancellationToken,
) -> (String, String) {
    let args: Value = match serde_json::from_str(raw_args) {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("Invalid JSON arguments for {tool_name}: {e}"),
                "error".to_string(),
            );
        }
    };

    match tool_name {
        "list_directory" => {
            let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            match run_list_directory(roots, path_str) {
                Ok(out) => (truncate_output(out), "done".to_string()),
                Err(e) => (e, "error".to_string()),
            }
        }
        "read_file" => {
            let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let start_line = args
                .get("start_line")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            let end_line = args
                .get("end_line")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            match run_read_file(roots, path_str, start_line, end_line) {
                Ok(out) => (truncate_output(out), "done".to_string()),
                Err(e) => (e, "error".to_string()),
            }
        }
        "search_files" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let path_opt = args.get("path").and_then(|v| v.as_str());
            match run_search_files(roots, query, path_opt) {
                Ok(out) => (truncate_output(out), "done".to_string()),
                Err(e) => (e, "error".to_string()),
            }
        }
        "find_files" => {
            let pattern = args.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let path_opt = args.get("path").and_then(|v| v.as_str());
            match run_find_files(roots, pattern, path_opt) {
                Ok(out) => (truncate_output(out), "done".to_string()),
                Err(e) => (e, "error".to_string()),
            }
        }
        "write_file" => {
            let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let resolved = match resolve_scoped_path(roots, path_str, false) {
                Ok(p) => p,
                Err(e) => return (e, "error".to_string()),
            };
            let display_path = strip_verbatim_prefix(&resolved);
            let lines = content.lines().count();
            let approved = approvals
                .request(
                    app,
                    conversation_id,
                    "write_file",
                    format!("Write {display_path} ({lines} lines)"),
                    content.to_string(),
                    cancel_token,
                )
                .await;
            if !approved {
                return (
                    "User rejected write_file.".to_string(),
                    "rejected".to_string(),
                );
            }
            if let Some(parent) = resolved.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                return (
                    format!("Failed to create parent directories: {e}"),
                    "error".to_string(),
                );
            }
            match fs::write(&resolved, content) {
                Ok(()) => (
                    format!(
                        "Wrote {} bytes ({lines} lines) to {display_path}.",
                        content.len()
                    ),
                    "done".to_string(),
                ),
                Err(e) => (format!("Failed to write file: {e}"), "error".to_string()),
            }
        }
        "edit_file" => {
            let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let replacement = args
                .get("replacement")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if target.is_empty() {
                return (
                    "target text cannot be empty.".to_string(),
                    "error".to_string(),
                );
            }
            let resolved = match resolve_scoped_path(roots, path_str, true) {
                Ok(p) => p,
                Err(e) => return (e, "error".to_string()),
            };
            let existing = match fs::read_to_string(&resolved) {
                Ok(s) => s,
                Err(e) => return (format!("Failed to read file: {e}"), "error".to_string()),
            };
            let occurrences = existing.matches(target).count();
            if occurrences == 0 {
                return (
                    "Target text was not found in the file. Read the file and try again with exact text.".to_string(),
                    "error".to_string(),
                );
            }
            let display_path = strip_verbatim_prefix(&resolved);
            let diff_preview = format!("--- before\n{target}\n+++ after\n{replacement}");
            let approved = approvals
                .request(
                    app,
                    conversation_id,
                    "edit_file",
                    format!(
                        "Edit {display_path} ({occurrences} match{})",
                        if occurrences == 1 { "" } else { "es" }
                    ),
                    diff_preview,
                    cancel_token,
                )
                .await;
            if !approved {
                return (
                    "User rejected edit_file.".to_string(),
                    "rejected".to_string(),
                );
            }
            let updated = existing.replace(target, replacement);
            match fs::write(&resolved, updated) {
                Ok(()) => (
                    format!("Updated {display_path} ({occurrences} replacement(s))."),
                    "done".to_string(),
                ),
                Err(e) => (format!("Failed to write file: {e}"), "error".to_string()),
            }
        }
        "run_command" => {
            let command = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let cwd_str = args.get("cwd").and_then(|v| v.as_str()).unwrap_or(".");
            if command.trim().is_empty() {
                return ("command cannot be empty.".to_string(), "error".to_string());
            }
            let resolved_cwd = match resolve_scoped_path(roots, cwd_str, true) {
                Ok(p) if p.is_dir() => p,
                Ok(p) => {
                    return (
                        format!(
                            "Working directory is not a folder: {}",
                            strip_verbatim_prefix(&p)
                        ),
                        "error".to_string(),
                    );
                }
                Err(e) => return (e, "error".to_string()),
            };
            let display_cwd = strip_verbatim_prefix(&resolved_cwd);
            let approved = approvals
                .request(
                    app,
                    conversation_id,
                    "run_command",
                    format!("Run command in {display_cwd}"),
                    command.to_string(),
                    cancel_token,
                )
                .await;
            if !approved {
                return (
                    "User rejected run_command.".to_string(),
                    "rejected".to_string(),
                );
            }
            match run_shell_command(command, &resolved_cwd, COMMAND_TIMEOUT, cancel_token).await {
                Ok(out) => (truncate_output(out), "done".to_string()),
                Err(e) => (e, "error".to_string()),
            }
        }
        other => (format!("Unknown tool: {other}"), "error".to_string()),
    }
}

fn run_list_directory(roots: &[String], path_str: &str) -> Result<String, String> {
    let dir = resolve_scoped_path(roots, path_str, true)?;
    if !dir.is_dir() {
        return Err(format!("Not a directory: {}", strip_verbatim_prefix(&dir)));
    }

    let mut entries = Vec::new();
    let rd = fs::read_dir(&dir).map_err(|e| format!("Failed to read directory: {e}"))?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir && IGNORED_DIRS.contains(&name.as_str()) {
            continue;
        }
        if is_dir {
            entries.push(format!("{name}/"));
        } else {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            entries.push(format!("{name} ({size} B)"));
        }
    }
    entries.sort();
    if entries.is_empty() {
        Ok("(empty directory)".to_string())
    } else {
        Ok(entries.join("\n"))
    }
}

fn run_read_file(
    roots: &[String],
    path_str: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> Result<String, String> {
    let file = resolve_scoped_path(roots, path_str, true)?;
    if !file.is_file() {
        return Err(format!("Not a file: {}", strip_verbatim_prefix(&file)));
    }
    let bytes = fs::read(&file).map_err(|e| format!("Failed to read file: {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let all_lines: Vec<&str> = text.lines().collect();
    let total = all_lines.len();

    let start = start_line.unwrap_or(1).max(1);
    let end = end_line.unwrap_or(total).min(total);
    if start > total && total > 0 {
        return Err(format!(
            "start_line {start} exceeds file length ({total} lines)."
        ));
    }

    let mut out = String::new();
    for (idx, line) in all_lines
        .iter()
        .enumerate()
        .skip(start.saturating_sub(1))
        .take(end.saturating_sub(start.saturating_sub(1)))
    {
        let formatted = format!("{:>4} | {line}\n", idx + 1);
        if out.len() + formatted.len() > MAX_READ_BYTES {
            out.push_str(&format!(
                "\n... (truncated at {MAX_READ_BYTES} bytes; file has {total} lines total)"
            ));
            break;
        }
        out.push_str(&formatted);
    }
    Ok(out)
}

fn run_search_files(
    roots: &[String],
    query: &str,
    path_opt: Option<&str>,
) -> Result<String, String> {
    if query.trim().is_empty() {
        return Err("search query cannot be empty.".to_string());
    }
    let needle = query.to_lowercase();
    let search_roots: Vec<std::path::PathBuf> = if let Some(p) = path_opt
        && !p.trim().is_empty()
    {
        vec![resolve_scoped_path(roots, p, true)?]
    } else {
        roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok())
            .collect()
    };

    let mut matches = Vec::new();
    for root in &search_roots {
        walk_and_search(root, root, &needle, &mut matches, 60);
        if matches.len() >= 60 {
            break;
        }
    }

    if matches.is_empty() {
        Ok(format!("No matches found for '{query}'."))
    } else {
        Ok(matches.join("\n"))
    }
}

fn walk_and_search(base: &Path, dir: &Path, needle: &str, matches: &mut Vec<String>, limit: usize) {
    if matches.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if matches.len() >= limit {
            return;
        }
        // Links and junctions can point outside the project folders.
        if entry.file_type().map_or(true, |kind| kind.is_symlink()) {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk_and_search(base, &path, needle, matches, limit);
        } else if path.is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > 512_000 {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            if bytes.contains(&0) {
                continue; // skip binary files
            }
            let text = String::from_utf8_lossy(&bytes);
            let rel = path
                .strip_prefix(base)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| strip_verbatim_prefix(&path));
            for (idx, line) in text.lines().enumerate() {
                if line.to_lowercase().contains(needle) {
                    let snippet: String = line.trim().chars().take(160).collect();
                    matches.push(format!("{rel}:{}: {snippet}", idx + 1));
                    if matches.len() >= limit {
                        return;
                    }
                }
            }
        }
    }
}

fn run_find_files(
    roots: &[String],
    pattern: &str,
    path_opt: Option<&str>,
) -> Result<String, String> {
    let needle = pattern.to_lowercase();
    let search_roots: Vec<std::path::PathBuf> = if let Some(p) = path_opt
        && !p.trim().is_empty()
    {
        vec![resolve_scoped_path(roots, p, true)?]
    } else {
        roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok())
            .collect()
    };

    let mut found = Vec::new();
    for root in &search_roots {
        walk_and_find(root, root, &needle, &mut found, 100);
        if found.len() >= 100 {
            break;
        }
    }

    if found.is_empty() {
        Ok(format!("No files matching '{pattern}'."))
    } else {
        Ok(found.join("\n"))
    }
}

fn walk_and_find(base: &Path, dir: &Path, needle: &str, found: &mut Vec<String>, limit: usize) {
    if found.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if found.len() >= limit {
            return;
        }
        // Links and junctions can point outside the project folders.
        if entry.file_type().map_or(true, |kind| kind.is_symlink()) {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk_and_find(base, &path, needle, found, limit);
        } else {
            let rel = path
                .strip_prefix(base)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| strip_verbatim_prefix(&path));
            if needle.is_empty() || rel.to_lowercase().contains(needle) {
                found.push(rel);
            }
        }
    }
}

async fn run_shell_command(
    command: &str,
    cwd: &Path,
    timeout: Duration,
    cancel_token: &CancellationToken,
) -> Result<String, String> {
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = tokio::process::Command::new("powershell");
        c.args(["-NoProfile", "-Command", command]);
        #[cfg(target_os = "windows")]
        {
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c
    } else {
        let mut c = tokio::process::Command::new("sh");
        c.args(["-c", command]);
        c
    };

    cmd.current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start command: {e}"))?;

    let pid = child.id();
    let wait = child.wait_with_output();
    tokio::pin!(wait);

    let output = tokio::select! {
        _ = cancel_token.cancelled() => {
            kill_process_tree(pid).await;
            return Err("Command cancelled.".to_string());
        }
        res = tokio::time::timeout(timeout, &mut wait) => {
            match res {
                Ok(Ok(out)) => out,
                Ok(Err(e)) => return Err(format!("Command error: {e}")),
                Err(_) => {
                    kill_process_tree(pid).await;
                    return Err(format!("Command timed out after {}s.", timeout.as_secs()));
                }
            }
        }
    };

    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    let mut combined = format!("Exit code: {code}\n");
    if !stdout.trim().is_empty() {
        combined.push_str(&stdout);
    }
    if !stderr.trim().is_empty() {
        if !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str("[stderr]\n");
        combined.push_str(&stderr);
    }
    Ok(combined)
}

/// Stops a command together with the processes it started.
async fn kill_process_tree(pid: Option<u32>) {
    let Some(pid) = pid else {
        return;
    };
    #[cfg(target_os = "windows")]
    {
        let _ = tokio::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }
    // Call killpg directly: the procps `kill` program misreads negative PIDs and can signal every
    // process of the user.
    #[cfg(unix)]
    if let Ok(group) = libc::pid_t::try_from(pid)
        && group > 1
    {
        // SAFETY: killpg only takes integers. The command was started as leader of its own group.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
}

fn truncate_output(s: String) -> String {
    if s.chars().count() <= MAX_OUTPUT_CHARS {
        s
    } else {
        let head: String = s.chars().take(MAX_OUTPUT_CHARS).collect();
        format!("{head}\n... (output truncated)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[cfg(unix)]
    fn link_dir(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    /// Junctions need no special rights, unlike symlinks on Windows.
    #[cfg(windows)]
    fn link_dir(target: &Path, link: &Path) {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn searches_do_not_follow_links_out_of_the_project() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(project.path().join("inside.txt"), "needle").unwrap();
        fs::write(outside.path().join("secret.txt"), "needle").unwrap();
        link_dir(outside.path(), &project.path().join("link"));

        let roots = [project.path().to_string_lossy().to_string()];
        let found = run_search_files(&roots, "needle", None).unwrap();
        assert!(found.contains("inside.txt") && !found.contains("secret.txt"));
        let files = run_find_files(&roots, ".txt", None).unwrap();
        assert!(files.contains("inside.txt") && !files.contains("secret.txt"));
    }

    /// Starts a child process that writes `late.txt` after 6 seconds unless it is killed.
    fn command_with_child() -> &'static str {
        if cfg!(target_os = "windows") {
            "Set-Content started.txt 1; powershell -NoProfile -Command 'Start-Sleep 6; Set-Content late.txt 1'"
        } else {
            "echo 1 > started.txt; sh -c 'sleep 6; echo 1 > late.txt'; true"
        }
    }

    /// The first shell start on a fresh machine can take longer than the timeouts tested here.
    async fn warm_up_shell(dir: &Path) {
        run_shell_command("exit 0", dir, COMMAND_TIMEOUT, &CancellationToken::new())
            .await
            .unwrap();
    }

    async fn assert_child_was_killed(dir: &Path, started: Instant) {
        assert!(dir.join("started.txt").exists());
        tokio::time::sleep(Duration::from_secs(12).saturating_sub(started.elapsed())).await;
        assert!(!dir.join("late.txt").exists());
    }

    #[tokio::test]
    async fn timed_out_command_kills_child_processes() {
        let dir = tempfile::tempdir().unwrap();
        warm_up_shell(dir.path()).await;
        let started = Instant::now();
        let result = run_shell_command(
            command_with_child(),
            dir.path(),
            Duration::from_secs(4),
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(result.unwrap_err(), "Command timed out after 4s.");
        assert_child_was_killed(dir.path(), started).await;
    }

    #[tokio::test]
    async fn cancelled_command_kills_child_processes() {
        let dir = tempfile::tempdir().unwrap();
        warm_up_shell(dir.path()).await;
        let started = Instant::now();
        let token = CancellationToken::new();
        let canceller = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            canceller.cancel();
        });
        let result =
            run_shell_command(command_with_child(), dir.path(), COMMAND_TIMEOUT, &token).await;
        assert_eq!(result.unwrap_err(), "Command cancelled.");
        assert_child_was_killed(dir.path(), started).await;
    }
}
