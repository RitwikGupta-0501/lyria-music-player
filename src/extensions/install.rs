use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{get_extensions_dir, open_directory_bg, AppState, ProviderInfo};

/// Computes the lowercase hex SHA-256 digest of a file using streaming 16 KB chunks
/// so large `.wasm` binaries are never buffered wholly in RAM.
pub(crate) fn sha256_file_hex(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    )
}

/// Resolves the target `.wasm` binary path for an extension manifest.
pub(crate) fn resolve_manifest_wasm_path(
    manifest_path: &Path,
    base_dir: &Path,
    main_file: &str,
) -> PathBuf {
    if !main_file.is_empty() {
        base_dir.join(main_file)
    } else if base_dir.join("main.wasm").exists() {
        base_dir.join("main.wasm")
    } else if base_dir.join("plugin.wasm").exists() {
        base_dir.join("plugin.wasm")
    } else {
        manifest_path.with_extension("wasm")
    }
}

pub(crate) fn parse_json_provider(
    manifest_path: &Path,
    base_dir: &Path,
    default_status: &str,
) -> Option<ProviderInfo> {
    let content = std::fs::read_to_string(manifest_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;

    let fallback_id = manifest_path.file_stem()?.to_string_lossy().into_owned();
    let id = json["id"].as_str().unwrap_or(&fallback_id).to_string();
    if id.is_empty() {
        return None;
    }
    let name = json["name"].as_str().unwrap_or(&id).to_string();
    let author = json["author"].as_str().unwrap_or("Unknown").to_string();
    let version = json["version"].as_str().unwrap_or("0.0.0").to_string();

    let main_file = json["main"].as_str().unwrap_or("");
    let target_file_path = resolve_manifest_wasm_path(manifest_path, base_dir, main_file);
    let checksum = if target_file_path.exists() {
        sha256_file_hex(&target_file_path)
    } else {
        None
    };

    let capabilities = json["capabilities"].as_array().map(|arr| {
        arr.iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect::<Vec<String>>()
    });

    let homepage = json["homepage"].as_str().map(str::to_string);
    let settings_schema = json["settings_schema"].as_str().map(str::to_string);
    let icon = json["icon"].as_str().map(str::to_string);
    let description = json["description"].as_str().map(str::to_string);

    Some(ProviderInfo {
        id,
        name,
        author,
        version,
        file_path: target_file_path.to_string_lossy().into_owned(),
        status: default_status.to_string(),
        error_message: None,
        checksum,
        capabilities,
        homepage,
        settings_schema,
        priority: 0,
        icon,
        settings: None,
        description,
    })
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    if let Ok(canonical_src) = src.canonicalize() {
        if dst.exists() {
            if let Ok(canonical_dst) = dst.canonicalize() {
                if canonical_src == canonical_dst {
                    return Ok(());
                }
                if canonical_dst.starts_with(&canonical_src) {
                    return Err("Cannot copy a directory into its own subdirectory".to_string());
                }
            }
        }
    }

    if !dst.exists() {
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    }

    const IGNORED: &[&str] = &["target", ".git", "node_modules", ".DS_Store", ".cargo"];

    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        if IGNORED.iter().any(|ig| ig.eq_ignore_ascii_case(&name_str)) {
            continue;
        }

        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let dest_path = dst.join(&file_name);
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), dest_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn extract_zip_extension(
    zip_path: &Path,
    extensions_dir: &Path,
) -> Result<PathBuf, String> {
    let file =
        std::fs::File::open(zip_path).map_err(|e| format!("Failed to open zip file: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;

    let default_folder_name = zip_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();

    let mut has_json_manifest = false;
    let mut has_wasm = false;
    let mut entries_info: Vec<(PathBuf, bool)> = Vec::new();
    let mut top_levels = HashSet::new();

    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index(i) {
            if let Some(enclosed) = file.enclosed_name() {
                let path_buf = enclosed.to_path_buf();
                if path_buf.as_os_str().is_empty() {
                    continue;
                }
                if let Some(first_comp) = path_buf.components().next() {
                    let first_str = first_comp.as_os_str().to_string_lossy();
                    if first_str == "__MACOSX" {
                        continue;
                    }
                    top_levels.insert(first_str.into_owned());
                }
                if !file.is_dir() {
                    let s = path_buf.to_string_lossy().to_lowercase();
                    if s.ends_with(".json") {
                        has_json_manifest = true;
                    } else if s.ends_with(".wasm") {
                        has_wasm = true;
                    }
                }
                entries_info.push((path_buf, file.is_dir()));
            }
        }
    }

    if !has_json_manifest {
        if has_wasm {
            return Err(
                "Archive is missing a manifest (.json). A companion manifest.json is required alongside the .wasm binary."
                    .to_string(),
            );
        }
        return Err(
            "Archive is not a valid extension: missing manifest.json or .wasm binary.".to_string(),
        );
    }

    let single_top_level = if top_levels.len() == 1 {
        top_levels.iter().next().cloned()
    } else {
        None
    };

    let single_top_is_dir = single_top_level.as_ref().is_some_and(|top| {
        entries_info.iter().any(|(p, is_dir)| {
            let mut comps = p.components();
            let matches_top = comps
                .next()
                .is_some_and(|c| c.as_os_str().to_string_lossy() == top.as_str());
            matches_top && (*is_dir || comps.next().is_some())
        })
    });

    // Determine whether we should unwrap an extra wrapper directory (e.g. outer/inner/manifest.json)
    let unwrap_prefix: Option<PathBuf> = if let Some(ref top) = single_top_level {
        if single_top_is_dir {
            let has_direct_ext_file = entries_info.iter().any(|(p, is_dir)| {
                if *is_dir {
                    return false;
                }
                let comps: Vec<_> = p.components().collect();
                if comps.len() == 2 && comps[0].as_os_str().to_string_lossy() == top.as_str() {
                    let name = comps[1].as_os_str().to_string_lossy().to_lowercase();
                    return name.ends_with(".json") || name.ends_with(".wasm");
                }
                false
            });

            if !has_direct_ext_file {
                let mut second_levels = HashSet::new();
                for (p, is_dir) in &entries_info {
                    let comps: Vec<_> = p.components().collect();
                    if comps.len() >= 2
                        && comps[0].as_os_str().to_string_lossy() == top.as_str()
                        && (comps.len() > 2 || *is_dir)
                    {
                        second_levels.insert(comps[1].as_os_str().to_string_lossy().into_owned());
                    }
                }
                if second_levels.len() == 1 {
                    Some(PathBuf::from(top))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let (target_base_dir, returned_dir) = if let Some(ref top) = single_top_level {
        if single_top_is_dir {
            if let Some(ref strip) = unwrap_prefix {
                let inner = entries_info
                    .iter()
                    .find_map(|(p, is_dir)| {
                        let rel = p.strip_prefix(strip).ok()?;
                        let mut comps = rel.components();
                        let first = comps.next()?;
                        if *is_dir || comps.next().is_some() {
                            Some(first.as_os_str().to_string_lossy().into_owned())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| default_folder_name.clone());
                (extensions_dir.to_path_buf(), extensions_dir.join(inner))
            } else {
                (extensions_dir.to_path_buf(), extensions_dir.join(top))
            }
        } else {
            let folder = extensions_dir.join(&default_folder_name);
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            (folder.clone(), folder)
        }
    } else {
        let folder = extensions_dir.join(&default_folder_name);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        (folder.clone(), folder)
    };

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Error reading zip entry #{i}: {e}"))?;
        let enclosed_name = match file.enclosed_name() {
            Some(path) => path.to_owned(),
            None => continue,
        };
        if enclosed_name
            .components()
            .next()
            .is_some_and(|c| c.as_os_str().to_string_lossy() == "__MACOSX")
        {
            continue;
        }

        let relative_path = if let Some(ref strip) = unwrap_prefix {
            match enclosed_name.strip_prefix(strip) {
                Ok(rel) if !rel.as_os_str().is_empty() => rel.to_path_buf(),
                _ => continue,
            }
        } else {
            enclosed_name
        };

        let outpath = target_base_dir.join(relative_path);

        if file.is_dir() {
            std::fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
            }
            let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut outfile).map_err(|e| e.to_string())?;
        }
    }

    Ok(returned_dir)
}

pub(crate) fn find_imported_provider<'a>(
    providers: &'a [ProviderInfo],
    target_prefix: &Path,
) -> Option<&'a ProviderInfo> {
    if target_prefix.is_file() {
        providers
            .iter()
            .find(|p| Path::new(&p.file_path) == target_prefix)
    } else {
        providers
            .iter()
            .find(|p| Path::new(&p.file_path).starts_with(target_prefix))
    }
}

pub async fn sync_providers(state: &AppState) -> Result<(), String> {
    let mut providers = Vec::new();
    let extensions_dir = get_extensions_dir()?;
    let default_status = if state.startup_config.onboarding_completed {
        "enabled"
    } else {
        "disabled"
    };

    if let Ok(entries) = std::fs::read_dir(&extensions_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext == "json" {
                    if let Some(p) = parse_json_provider(&path, &extensions_dir, default_status) {
                        providers.push(p);
                    }
                }
            } else if path.is_dir() {
                let mut found_provider = false;
                for candidate in ["manifest.json", "extension.json"] {
                    let manifest_file = path.join(candidate);
                    if manifest_file.exists() {
                        if let Some(p) = parse_json_provider(&manifest_file, &path, default_status)
                        {
                            providers.push(p);
                            found_provider = true;
                            break;
                        }
                    }
                }

                if !found_provider {
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub_entry in sub_entries.filter_map(|e| e.ok()) {
                            let sub_path = sub_entry.path();
                            if sub_path.is_file()
                                && sub_path.extension().and_then(|e| e.to_str()) == Some("json")
                            {
                                if let Some(p) =
                                    parse_json_provider(&sub_path, &path, default_status)
                                {
                                    providers.push(p);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let (tx, rx) = tokio::sync::oneshot::channel();
    state
        .db_tx
        .send(crate::db::DbRequest::SyncProviders {
            providers,
            resp: tx,
        })
        .map_err(|e| e.to_string())?;
    rx.await.map_err(|e| e.to_string())??;

    Ok(())
}

/// Sanitizes an extension ID for use as a directory name inside `extensions/`.
pub(crate) fn sanitize_extension_dir_name(raw_id: &str) -> String {
    let trimmed = raw_id.trim();
    let without_wasm = trimmed.strip_suffix(".wasm").unwrap_or(trimmed);
    let sanitized: String = without_wasm
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = sanitized.trim_matches(|c| c == '.' || c == '-');
    if cleaned.is_empty() {
        "extension".to_string()
    } else {
        cleaned.to_string()
    }
}

fn find_manifest_in_dir(dir: &Path) -> Option<PathBuf> {
    for candidate in ["manifest.json", "extension.json"] {
        let p = dir.join(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                return Some(p);
            }
        }
    }
    None
}

fn read_manifest_id_and_main(manifest_path: &Path) -> Option<(String, Option<String>)> {
    let content = std::fs::read_to_string(manifest_path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
    let fallback_id = manifest_path.file_stem()?.to_string_lossy().into_owned();
    let id = json["id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&fallback_id)
        .to_string();
    let main_file = json["main"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some((id, main_file))
}

pub(crate) fn write_extension_checksum_sidecar(dir: &Path) {
    let Some(manifest_path) = find_manifest_in_dir(dir) else {
        return;
    };
    let main_file = read_manifest_id_and_main(&manifest_path)
        .and_then(|(_, main)| main)
        .unwrap_or_default();
    let target_wasm = resolve_manifest_wasm_path(&manifest_path, dir, &main_file);
    if !target_wasm.exists() {
        return;
    }
    if let Some(hex) = sha256_file_hex(&target_wasm) {
        let file_name = target_wasm
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "plugin.wasm".to_string());
        let _ = std::fs::write(dir.join("checksum.sha256"), format!("{hex}  {file_name}\n"));
    }
}

pub(crate) fn normalize_imported_extension_dir(
    extensions_dir: &Path,
    staged_dir: &Path,
) -> Result<PathBuf, String> {
    let manifest_path = find_manifest_in_dir(staged_dir)
        .ok_or_else(|| "Imported extension is missing a manifest (.json) file.".to_string())?;
    let (raw_id, _) = read_manifest_id_and_main(&manifest_path)
        .ok_or_else(|| "Failed to parse extension manifest JSON.".to_string())?;
    let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));

    if staged_dir != target_dir {
        if target_dir.exists() {
            std::fs::remove_dir_all(&target_dir)
                .map_err(|e| format!("Failed to replace existing extension folder: {e}"))?;
        }
        if std::fs::rename(staged_dir, &target_dir).is_err() {
            copy_dir_all(staged_dir, &target_dir)?;
            let _ = std::fs::remove_dir_all(staged_dir);
        }
    }

    write_extension_checksum_sidecar(&target_dir);
    Ok(target_dir)
}

pub async fn import_extension(state: &AppState, path: String) -> Result<ProviderInfo, String> {
    let source_path = PathBuf::from(&path);
    if !source_path.exists() {
        return Err(format!("Source path does not exist: {path}"));
    }

    let extensions_dir = get_extensions_dir()?;

    let target_prefix = tokio::task::spawn_blocking(move || -> Result<PathBuf, String> {
        if source_path.is_dir() {
            let manifest_path = find_manifest_in_dir(&source_path).ok_or_else(|| {
                "Selected folder is missing a manifest (.json) file at the folder root.".to_string()
            })?;
            let (raw_id, _) = read_manifest_id_and_main(&manifest_path)
                .ok_or_else(|| "Failed to parse extension manifest JSON.".to_string())?;
            let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));
            if source_path != target_dir {
                if target_dir.exists() {
                    std::fs::remove_dir_all(&target_dir)
                        .map_err(|e| format!("Failed to replace existing extension folder: {e}"))?;
                }
                copy_dir_all(&source_path, &target_dir)?;
            }
            write_extension_checksum_sidecar(&target_dir);
            Ok(target_dir)
        } else {
            let ext = source_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "zip" {
                let extracted_dir = extract_zip_extension(&source_path, &extensions_dir)?;
                normalize_imported_extension_dir(&extensions_dir, &extracted_dir)
            } else if ext == "wasm" {
                let matching_json = source_path.with_extension("json");
                if !matching_json.exists() {
                    return Err(
                        "Standalone .wasm files require a matching .json manifest in the same folder."
                            .to_string(),
                    );
                }

                let (raw_id, _) = read_manifest_id_and_main(&matching_json)
                    .ok_or_else(|| "Failed to parse companion .json manifest.".to_string())?;
                let target_dir = extensions_dir.join(sanitize_extension_dir_name(&raw_id));
                if target_dir.exists() {
                    std::fs::remove_dir_all(&target_dir)
                        .map_err(|e| format!("Failed to replace existing extension folder: {e}"))?;
                }
                std::fs::create_dir_all(&target_dir)
                    .map_err(|e| format!("Failed to create extension directory: {e}"))?;

                let file_name = source_path
                    .file_name()
                    .ok_or_else(|| "Invalid file name".to_string())?;
                let target_wasm = target_dir.join(file_name);
                std::fs::copy(&source_path, &target_wasm)
                    .map_err(|e| format!("Failed to copy file: {e}"))?;

                let target_json = target_dir.join("manifest.json");
                std::fs::copy(&matching_json, &target_json)
                    .map_err(|e| format!("Failed to copy manifest: {e}"))?;

                write_extension_checksum_sidecar(&target_dir);
                Ok(target_dir)
            } else {
                Err(
                    "Unsupported format. Please select a .zip, .wasm, or extension directory."
                        .to_string(),
                )
            }
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    sync_providers(state).await?;

    let all = state
        .db_client
        .read(crate::db::queries::get_providers, |resp| {
            crate::db::DbRequest::GetProviders { resp }
        })
        .await?;

    if let Some(matched) = find_imported_provider(&all, &target_prefix) {
        return Ok(matched.clone());
    }

    Err(
        "Extension package copied, but no valid manifest (manifest.json) or metadata found."
            .to_string(),
    )
}

pub fn open_extensions_folder() -> Result<(), String> {
    let extensions_dir = get_extensions_dir()?;
    open_directory_bg(extensions_dir);
    Ok(())
}
