//! Persistence Layer — file I/O for .budget / .ercbudget project files.
//!
//! Projects are stored as UTF-8 JSON files with a `.budget` extension (the
//! original name, `.ercbudget`, is the very same format and is still read):
//! loading never inspects the extension, only the dialogs in the UI filter on it.
//! All Decimal values are serialised as strings within the domain entities.
//!
//! Format versioning: the `format_version` field enables future migrations
//! without breaking existing files.
//!
//! `ProjectFile` also carries an optional `execution_data` block (format
//! v1.1), added in Milestone 1 Step 7 so the ERC Execution Application can
//! enrich a `.ercbudget` file without the Budget Application ever needing to
//! understand execution-specific types. It is opaque `serde_json::Value`
//! here — `erc-execution` deserialises it into its own typed
//! `ExecutionData` struct — which keeps `erc-core` free of any dependency on
//! execution-specific types. The Budget Application only ever writes
//! `execution_data: None`, and `skip_serializing_if` means the field is
//! simply absent from files it produces, so v1.0 files stay v1.0.

use crate::domain::entities::Project;
use crate::error::AppError;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::str::FromStr;

/// The current .ercbudget file format version written by this crate's
/// `save_project`. Readers must also accept "1.1" (see `load_project`).
pub const CURRENT_FORMAT_VERSION: &str = "1.0";

/// The top-level wrapper written to disk.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectFile {
    pub format_version: String,
    pub created_at: String,
    pub updated_at: String,
    pub project: Project,
    /// Opaque to `erc-core` — typed as `Option<ExecutionData>` by
    /// `erc-execution`. `None`/absent for every file the Budget Application
    /// produces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_data: Option<serde_json::Value>,
}

/// Save a project to a file.
pub fn save_project(project: &Project, path: &Path) -> Result<(), AppError> {
    let now = chrono::Utc::now().to_rfc3339();

    // Read existing created_at if the file already exists.
    let created_at = if path.exists() {
        read_created_at(path).unwrap_or_else(|_| now.clone())
    } else {
        now.clone()
    };

    let file = ProjectFile {
        format_version: CURRENT_FORMAT_VERSION.to_string(),
        created_at,
        updated_at: now,
        project: project.clone(),
        execution_data: None,
    };

    let json = serde_json::to_string_pretty(&file)
        .map_err(|e| AppError::Persistence(format!("Failed to serialise project: {e}")))?;

    std::fs::write(path, json.as_bytes()).map_err(|e| {
        AppError::Persistence(format!("Failed to write file {}: {e}", path.display()))
    })?;

    Ok(())
}

/// Load a project from a file.
pub fn load_project(path: &Path) -> Result<Project, AppError> {
    let json = std::fs::read_to_string(path).map_err(|e| {
        AppError::Persistence(format!("Failed to read file {}: {e}", path.display()))
    })?;

    let file: ProjectFile = serde_json::from_str(&json).map_err(|e| {
        AppError::Persistence(format!(
            "Failed to parse project file (is this a valid .ercbudget file?): {e}"
        ))
    })?;

    // Future: migrate format versions here if file.format_version != CURRENT_FORMAT_VERSION.

    let mut project = file.project;
    migrate_legacy_subcontracting(&json, &mut project);

    Ok(project)
}

/// Pre-itemization files (before Category B became a list of
/// `SubcontractingItem`s) had a single `"subcontracting": {"amount_eur":
/// ..., "work_package_id": ...}` lump sum instead of `subcontracting_items`.
/// `#[serde(default)]` on the new field means such a file still loads
/// (with an empty list) rather than erroring — this recovers the old
/// nonzero amount, if any, into a single migrated item so it isn't silently
/// dropped on first open after upgrading. Runs once per load; the next save
/// writes the new format and the old key is gone from the file for good.
fn migrate_legacy_subcontracting(raw_json: &str, project: &mut Project) {
    if !project.subcontracting_items.is_empty() {
        return;
    }
    let Ok(root) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return;
    };
    let Some(old) = root.get("project").and_then(|p| p.get("subcontracting")) else {
        return;
    };
    let Some(amount_str) = old.get("amount_eur").and_then(|v| v.as_str()) else {
        return;
    };
    let Ok(amount) = Decimal::from_str(amount_str) else {
        return;
    };
    if amount <= Decimal::ZERO {
        return;
    }
    let wp_id = old
        .get("work_package_id")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u8;

    project
        .subcontracting_items
        .push(crate::domain::entities::SubcontractingItem {
            id: uuid::Uuid::new_v4(),
            name: "Subcontracting".to_string(),
            amount_eur: amount,
            notes: Some("Migrated automatically from a pre-itemized project file.".to_string()),
            work_package_ids: vec![wp_id],
        });
}

/// Auto-save to a temporary file (called after every mutation).
/// The temp path is a sibling of the project file — its full name plus
/// `.autosave` (`x.budget` → `x.budget.autosave`, `x.ercbudget` →
/// `x.ercbudget.autosave`) — or falls back to the system temp directory.
pub fn auto_save(project: &Project, project_path: Option<&Path>) -> Result<(), AppError> {
    let auto_path = match project_path {
        Some(p) => {
            let mut name = p.as_os_str().to_owned();
            name.push(".autosave");
            std::path::PathBuf::from(name)
        }
        None => {
            let mut temp = std::env::temp_dir();
            temp.push(format!("erc-budget-autosave-{}.budget", project.id));
            temp
        }
    };
    save_project(project, &auto_path)
}

/// Read the created_at timestamp from an existing file without full deserialisation.
fn read_created_at(path: &Path) -> Result<String, AppError> {
    let json = std::fs::read_to_string(path).map_err(|e| AppError::Persistence(e.to_string()))?;
    let value: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| AppError::Persistence(e.to_string()))?;
    let ts = value
        .get("created_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if ts.is_empty() {
        Err(AppError::Persistence("No created_at in file".to_string()))
    } else {
        Ok(ts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{FundingModel, Project, ProjectConfig};
    use rust_decimal_macros::dec;

    fn make_project() -> Project {
        let config = ProjectConfig {
            project_title: "Persistence Test".to_string(),
            pi_name: "PI".to_string(),
            call_reference: "ERC-2025-CoG".to_string(),
            duration_years: 1,
            work_package_count: 1,
            work_package_names: vec![None],
            work_package_start_months: vec![1],
            work_package_end_months: vec![12],
            default_inflation_rate_pct: dec!(0),
            try_eur_rate: dec!(50),
            indirect_cost_rate_pct: dec!(25),
            rate_version_id: "from_2025_05_13".to_string(),
            call_opening_date: None,
            project_start_date: None,
            funding_model: FundingModel::LumpSum,
        };
        Project::new(config)
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "erc-core-persistence-test-{name}-{}.ercbudget",
            std::process::id()
        ))
    }

    #[test]
    fn test_v1_0_file_without_execution_data_loads_with_none() {
        // A real v1.0 file has no `execution_data` key at all. Confirms the
        // Budget App (which only knows format 1.0) can still open any file
        // it — or an older version of itself — has ever produced.
        let json = r#"{
            "format_version": "1.0",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "project": {
                "id": "11111111-1111-4111-8111-111111111111",
                "config": {
                    "project_title": "Legacy",
                    "pi_name": "PI",
                    "call_reference": "ERC-2025-CoG",
                    "duration_years": 1,
                    "work_package_count": 1,
                    "work_package_names": [null],
                    "work_package_start_months": [1],
                    "work_package_end_months": [12],
                    "default_inflation_rate_pct": "0",
                    "try_eur_rate": "50",
                    "indirect_cost_rate_pct": "25",
                    "rate_version_id": "from_2025_05_13",
                    "call_opening_date": null
                },
                "personnel_roles": [],
                "equipment_items": [],
                "trips": [],
                "other_cost_items": [],
                "subcontracting": { "amount_eur": "0", "work_package_id": 1 },
                "cfs_warning_dismissed": false
            }
        }"#;

        let file: ProjectFile = serde_json::from_str(json).expect("v1.0 file must parse");
        assert_eq!(file.format_version, "1.0");
        assert!(file.execution_data.is_none());
        assert_eq!(file.project.config.project_title, "Legacy");
    }

    #[test]
    fn test_v1_1_file_with_execution_data_loads_and_preserves_it() {
        let json = r#"{
            "format_version": "1.1",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-03-01T00:00:00Z",
            "project": {
                "id": "11111111-1111-4111-8111-111111111111",
                "config": {
                    "project_title": "With Execution Data",
                    "pi_name": "PI",
                    "call_reference": "ERC-2025-CoG",
                    "duration_years": 1,
                    "work_package_count": 1,
                    "work_package_names": [null],
                    "work_package_start_months": [1],
                    "work_package_end_months": [12],
                    "default_inflation_rate_pct": "0",
                    "try_eur_rate": "50",
                    "indirect_cost_rate_pct": "25",
                    "rate_version_id": "from_2025_05_13",
                    "call_opening_date": null
                },
                "personnel_roles": [],
                "equipment_items": [],
                "trips": [],
                "other_cost_items": [],
                "subcontracting": { "amount_eur": "0", "work_package_id": 1 },
                "cfs_warning_dismissed": false
            },
            "execution_data": { "schema_version": "1.0", "reporting_periods": [] }
        }"#;

        let file: ProjectFile = serde_json::from_str(json).expect("v1.1 file must parse");
        assert_eq!(file.format_version, "1.1");
        let exec = file.execution_data.expect("execution_data must be Some");
        assert_eq!(exec["schema_version"], "1.0");
    }

    #[test]
    fn test_save_project_never_writes_execution_data_field() {
        // The Budget Application must never write this field itself — only
        // erc-execution does. Guards against a future accidental regression
        // (e.g. a default derive) reintroducing it as `null` in every file.
        let project = make_project();
        let path = temp_path("no-exec-data-on-save");
        save_project(&project, &path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert!(
            !raw.contains("execution_data"),
            "save_project must not emit the execution_data field"
        );
    }

    #[test]
    fn test_save_and_load_roundtrip_preserves_project() {
        let project = make_project();
        let path = temp_path("roundtrip");
        save_project(&project, &path).unwrap();
        let reloaded = load_project(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(project.id, reloaded.id);
        assert_eq!(project.config.project_title, reloaded.config.project_title);
    }

    #[test]
    fn test_project_file_loads_regardless_of_extension() {
        // The loader never looks at the extension: `.budget` (new name) and
        // `.ercbudget` (original) files are the same JSON format.
        let project = make_project();
        let legacy = temp_path("ext-legacy");
        let renamed = legacy.with_extension("budget");
        save_project(&project, &legacy).unwrap();
        std::fs::copy(&legacy, &renamed).unwrap();
        let reloaded = load_project(&renamed).unwrap();
        std::fs::remove_file(&legacy).ok();
        std::fs::remove_file(&renamed).ok();
        assert_eq!(project.id, reloaded.id);
    }

    #[test]
    fn test_save_project_preserves_created_at_on_resave() {
        let project = make_project();
        let path = temp_path("preserve-created-at");
        save_project(&project, &path).unwrap();
        let first_created_at = read_created_at(&path).unwrap();

        // Resave — created_at must not change, only updated_at.
        save_project(&project, &path).unwrap();
        let second_created_at = read_created_at(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(first_created_at, second_created_at);
    }

    #[test]
    fn test_auto_save_writes_autosave_sibling() {
        let project = make_project();
        let path = temp_path("autosave-base");
        let autosave_path = path.with_extension("ercbudget.autosave");
        std::fs::remove_file(&autosave_path).ok();

        auto_save(&project, Some(&path)).unwrap();
        assert!(autosave_path.exists());
        std::fs::remove_file(&autosave_path).ok();
    }

    #[test]
    fn test_auto_save_sibling_follows_the_project_files_extension() {
        let project = make_project();
        let path = temp_path("autosave-budget").with_extension("budget");
        let autosave_path = path.with_extension("budget.autosave");
        std::fs::remove_file(&autosave_path).ok();

        auto_save(&project, Some(&path)).unwrap();
        assert!(autosave_path.exists());
        std::fs::remove_file(&autosave_path).ok();
    }

    #[test]
    fn test_load_project_migrates_legacy_nonzero_subcontracting_lump_sum() {
        // A pre-itemization file with a nonzero old-format "subcontracting"
        // lump sum must not silently lose that amount — load_project should
        // recover it as a single SubcontractingItem.
        let json = r#"{
            "format_version": "1.0",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "project": {
                "id": "11111111-1111-4111-8111-111111111111",
                "config": {
                    "project_title": "Legacy With Subcontracting",
                    "pi_name": "PI",
                    "call_reference": "ERC-2025-CoG",
                    "duration_years": 1,
                    "work_package_count": 2,
                    "work_package_names": [null, null],
                    "work_package_start_months": [1, 1],
                    "work_package_end_months": [12, 12],
                    "default_inflation_rate_pct": "0",
                    "try_eur_rate": "50",
                    "indirect_cost_rate_pct": "25",
                    "rate_version_id": "from_2025_05_13",
                    "call_opening_date": null
                },
                "personnel_roles": [],
                "equipment_items": [],
                "trips": [],
                "other_cost_items": [],
                "subcontracting": { "amount_eur": "20000", "work_package_id": 2 },
                "cfs_warning_dismissed": false
            }
        }"#;

        let path = temp_path("legacy-subcontracting-migration");
        std::fs::write(&path, json).unwrap();
        let project = load_project(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(project.subcontracting_items.len(), 1);
        let item = &project.subcontracting_items[0];
        assert_eq!(item.amount_eur, rust_decimal_macros::dec!(20000));
        assert_eq!(item.work_package_ids, vec![2]);
    }

    #[test]
    fn test_load_project_ignores_legacy_zero_subcontracting() {
        // A pre-itemization file whose lump sum was zero (the common case —
        // most projects never used subcontracting) should not synthesize a
        // spurious €0 item.
        let json = r#"{
            "format_version": "1.0",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "project": {
                "id": "11111111-1111-4111-8111-111111111111",
                "config": {
                    "project_title": "Legacy Zero Subcontracting",
                    "pi_name": "PI",
                    "call_reference": "ERC-2025-CoG",
                    "duration_years": 1,
                    "work_package_count": 1,
                    "work_package_names": [null],
                    "work_package_start_months": [1],
                    "work_package_end_months": [12],
                    "default_inflation_rate_pct": "0",
                    "try_eur_rate": "50",
                    "indirect_cost_rate_pct": "25",
                    "rate_version_id": "from_2025_05_13",
                    "call_opening_date": null
                },
                "personnel_roles": [],
                "equipment_items": [],
                "trips": [],
                "other_cost_items": [],
                "subcontracting": { "amount_eur": "0", "work_package_id": 1 },
                "cfs_warning_dismissed": false
            }
        }"#;

        let path = temp_path("legacy-zero-subcontracting");
        std::fs::write(&path, json).unwrap();
        let project = load_project(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert!(project.subcontracting_items.is_empty());
    }
}
