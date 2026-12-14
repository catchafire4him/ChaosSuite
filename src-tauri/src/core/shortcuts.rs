use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutEntry {
    pub module: String,
    pub action: String,
    pub binding: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutConflict {
    pub normalized_binding: String,
    pub entries: Vec<ShortcutEntry>,
}

fn normalize_binding(raw: &str) -> String {
    let mut parts: Vec<String> = raw
        .split('+')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| match s.as_str() {
            "control" | "ctrl" => "ctrl".to_string(),
            "shift" => "shift".to_string(),
            "alt" | "option" => "alt".to_string(),
            "super" | "meta" | "win" | "cmd" => "super".to_string(),
            other => other.to_string(),
        })
        .collect();
    parts.sort();
    parts.join("+")
}

/// Detects duplicate/conflicting hotkeys across all enabled modules (Clip, Snip, Voice).
pub fn find_conflicts(entries: &[ShortcutEntry]) -> Vec<ShortcutConflict> {
    let mut grouped: HashMap<String, Vec<ShortcutEntry>> = HashMap::new();
    for entry in entries {
        if !entry.enabled || entry.binding.trim().is_empty() {
            continue;
        }
        let norm = normalize_binding(&entry.binding);
        if norm.is_empty() {
            continue;
        }
        grouped.entry(norm).or_default().push(entry.clone());
    }

    let mut conflicts: Vec<ShortcutConflict> = grouped
        .into_iter()
        .filter(|(_, list)| list.len() > 1)
        .map(|(normalized_binding, entries)| ShortcutConflict {
            normalized_binding,
            entries,
        })
        .collect();
    conflicts.sort_by(|a, b| a.normalized_binding.cmp(&b.normalized_binding));
    conflicts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cross_module_conflict() {
        let entries = vec![
            ShortcutEntry {
                module: "clip".into(),
                action: "Open Palette".into(),
                binding: "Ctrl+Shift+V".into(),
                enabled: true,
            },
            ShortcutEntry {
                module: "snip".into(),
                action: "Region Capture".into(),
                binding: "Shift+Control+v".into(),
                enabled: true,
            },
            ShortcutEntry {
                module: "voice".into(),
                action: "Dictation".into(),
                binding: "RightCtrl".into(),
                enabled: false,
            },
        ];
        let conflicts = find_conflicts(&entries);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].entries.len(), 2);
    }
}
