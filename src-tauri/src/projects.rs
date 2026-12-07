use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub roots: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Project {
    pub fn new(name: String, roots: Vec<String>) -> Result<Self, String> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err("Project name cannot be empty.".to_string());
        }
        let canonical_roots = normalize_roots(&roots)?;
        if canonical_roots.is_empty() {
            return Err("Select at least one folder for the project.".to_string());
        }
        let now = Utc::now().to_rfc3339();
        Ok(Self {
            id: Uuid::new_v4().to_string(),
            name: trimmed,
            roots: canonical_roots,
            created_at: now.clone(),
            updated_at: now,
        })
    }
}

pub fn normalize_roots(roots: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for raw in roots {
        let p = Path::new(raw.trim());
        if !p.exists() || !p.is_dir() {
            return Err(format!("Folder does not exist: {}", p.display()));
        }
        let canon = fs::canonicalize(p)
            .map_err(|e| format!("Failed to resolve folder {}: {e}", p.display()))?;
        let display = strip_verbatim_prefix(&canon);
        if !out.contains(&display) {
            out.push(display);
        }
    }
    Ok(out)
}

/// Strip Windows `\\?\` extended-length prefix for clean display & comparison.
pub fn strip_verbatim_prefix(path: &Path) -> String {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        s.to_string()
    }
}

fn canonical_root_paths(roots: &[String]) -> Vec<PathBuf> {
    roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok())
        .collect()
}

/// Resolve a user/model-supplied path strictly within the allowed project roots.
/// - Relative paths resolve against the first project root (or a root whose folder name matches the first component).
/// - Absolute paths must reside inside one of the project roots.
/// - Works for both existing paths and not-yet-created file paths (canonicalizes nearest existing ancestor).
/// - Rejects any `..` traversal or symlink escape outside the project roots.
pub fn resolve_scoped_path(
    roots: &[String],
    raw_path: &str,
    must_exist: bool,
) -> Result<PathBuf, String> {
    let canon_roots = canonical_root_paths(roots);
    if canon_roots.is_empty() {
        return Err("Project has no valid accessible folders.".to_string());
    }

    let trimmed = raw_path.trim();
    let candidate = if trimmed.is_empty() || trimmed == "." {
        canon_roots[0].clone()
    } else {
        let p = Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            // If multi-root project and path starts with a root's folder name, match that root
            let mut base = &canon_roots[0];
            if canon_roots.len() > 1
                && let Some(Component::Normal(first)) = p.components().next()
            {
                for root in &canon_roots {
                    if root.file_name() == Some(first) {
                        let remainder: PathBuf = p.components().skip(1).collect();
                        return resolve_against_roots(
                            &canon_roots,
                            &root.join(remainder),
                            must_exist,
                        );
                    }
                }
                base = &canon_roots[0];
            }
            base.join(p)
        }
    };

    resolve_against_roots(&canon_roots, &candidate, must_exist)
}

fn resolve_against_roots(
    canon_roots: &[PathBuf],
    candidate: &Path,
    must_exist: bool,
) -> Result<PathBuf, String> {
    let resolved = if candidate.exists() {
        fs::canonicalize(candidate)
            .map_err(|e| format!("Failed to resolve path {}: {e}", candidate.display()))?
    } else if must_exist {
        return Err(format!("Path does not exist: {}", candidate.display()));
    } else {
        // Walk up to the nearest existing ancestor, canonicalize it, and append normalized tail
        let mut ancestor = candidate.to_path_buf();
        let mut tail_parts = Vec::new();
        while !ancestor.exists() {
            let Some(name) = ancestor.file_name() else {
                return Err(format!("Invalid path: {}", candidate.display()));
            };
            tail_parts.push(name.to_os_string());
            let Some(parent) = ancestor.parent() else {
                return Err(format!("Invalid path: {}", candidate.display()));
            };
            ancestor = parent.to_path_buf();
        }
        let mut base = fs::canonicalize(&ancestor)
            .map_err(|e| format!("Failed to resolve parent {}: {e}", ancestor.display()))?;
        for part in tail_parts.into_iter().rev() {
            let s = part.to_string_lossy();
            if s == ".." || s == "." {
                return Err("Path traversal segments are not allowed.".to_string());
            }
            base.push(part);
        }
        base
    };

    if canon_roots.iter().any(|root| resolved.starts_with(root)) {
        Ok(resolved)
    } else {
        Err(format!(
            "Access denied: '{}' is outside the allowed project folders.",
            strip_verbatim_prefix(&resolved)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn scoped_path_allows_inside_and_blocks_escape() {
        let root_a = tempdir().unwrap();
        let root_b = tempdir().unwrap();
        let outside = tempdir().unwrap();

        let sub = root_a.path().join("src");
        fs::create_dir_all(&sub).unwrap();
        let file = sub.join("main.rs");
        fs::write(&file, "fn main() {}").unwrap();

        let outside_file = outside.path().join("secret.txt");
        fs::write(&outside_file, "secret").unwrap();

        let roots = vec![
            root_a.path().to_string_lossy().to_string(),
            root_b.path().to_string_lossy().to_string(),
        ];

        // Relative inside root A works
        assert!(resolve_scoped_path(&roots, "src/main.rs", true).is_ok());
        // New file inside root A works
        assert!(resolve_scoped_path(&roots, "src/new_module.rs", false).is_ok());
        // Absolute path inside root B works
        let new_b = root_b.path().join("notes.md");
        assert!(resolve_scoped_path(&roots, &new_b.to_string_lossy(), false).is_ok());
        // Absolute path outside both roots is denied
        assert!(resolve_scoped_path(&roots, &outside_file.to_string_lossy(), true).is_err());
        // Traversal escape is denied
        assert!(resolve_scoped_path(&roots, "../../secret.txt", false).is_err());
    }
}
