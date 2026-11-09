#!/usr/bin/env python3
"""
Packaging & File Preservation Verification Script
Validates:
1. Flatpak manifest YAML syntax, runtime, and finish-args.
2. Verification of Table 1 (Files to Modify and Relocate) and Table 3 (Files to Delete).
3. Preservation of src/lib.rs, src/queue/, src/download/, and src/lyrics/.
"""

import os
import re

PLAN_PATH = "/home/ritwikg/Repository/echo-desktop/docs/migration_plan_tauri_to_egui.md"

def test_flatpak_manifest():
    print(">>> Validating Flatpak Manifest in Migration Plan <<<")
    with open(PLAN_PATH, "r") as f:
        content = f.read()

    # Extract Flatpak manifest block
    match = re.search(r"```yaml\n(app-id: org\.lyria\.Lyria.*?)```", content, re.DOTALL)
    assert match, "Flatpak manifest yaml block not found in plan"
    manifest_yaml = match.group(1)

    # Check key requirements
    assert "runtime: org.gnome.Platform" in manifest_yaml, "Must target org.gnome.Platform"
    assert "runtime-version: '47'" in manifest_yaml, "Must target runtime-version 47"
    assert "sdk: org.gnome.Sdk" in manifest_yaml, "Must target org.gnome.Sdk"
    assert "--own-name=org.mpris.MediaPlayer2.lyria" in manifest_yaml, "Must include --own-name=org.mpris.MediaPlayer2.lyria"
    assert "--own-name=org.mpris.MediaPlayer2.*" in manifest_yaml, "Must include --own-name=org.mpris.MediaPlayer2.*"
    assert "--bin lyria --bin lyria-attestation-worker" in manifest_yaml, "Must build both binaries"
    assert "target/release/lyria-attestation-worker /app/bin/lyria-attestation-worker" in manifest_yaml, "Must install worker"

    print("  - Runtime: org.gnome.Platform 47 (GNOME 47)")
    print("  - MPRIS Bus Name Ownership: --own-name=org.mpris.MediaPlayer2.lyria")
    print("  - Dual Binary Build: lyria + lyria-attestation-worker")
    print("  => Flatpak manifest specification: VALIDATED.\n")

def test_table_preservation():
    print(">>> Validating Table 1 & Table 3 File Preservation <<<")
    with open(PLAN_PATH, "r") as f:
        content = f.read()

    # Check Table 1 contains the preserved subsystems
    table1_match = re.search(r"#### 1\. Files to Modify and Relocate.*?\n\n(.*?)\n\n#### 2\. Files to Create", content, re.DOTALL)
    assert table1_match, "Table 1 not found"
    table1 = table1_match.group(1)

    preserved_targets = [
        "src/lib.rs",
        "src/queue/",
        "src/download/",
        "src/lyrics/",
        "src/feature_flags.rs",
        "src/telemetry.rs",
        "src/audio/mod.rs",
        "src/audio/symphonia_source.rs",
        "src/audio/media_controls.rs",
        "src/db/mod.rs",
        "src/providers/wasm_bridge.rs",
        "src/logger.rs",
    ]

    for target in preserved_targets:
        assert target in table1, f"Preserved target '{target}' missing from Table 1"
        print(f"  - Table 1 preserves: {target}")

    # Check Table 3 to ensure NONE of the preserved engines are marked for deletion
    table3_match = re.search(r"#### 3\. Files and Directories to Delete.*?\n\n(.*?)\n\n### 8\.3", content, re.DOTALL)
    assert table3_match, "Table 3 not found"
    table3 = table3_match.group(1)

    print("\n  [Checking Table 3 Deletions]")
    deleted_lines = [line.strip() for line in table3.split("\n") if line.strip().startswith("| `")]
    for line in deleted_lines:
        path = line.split("|")[1].strip().replace("`", "")
        # Ensure preserved files are not in deletion list
        for target in ["src/lib.rs", "src/queue/autoplay.rs", "src/queue/persistence.rs",
                       "src/download/manager.rs", "src/lyrics/parser.rs"]:
            assert target not in path, f"CRITICAL: Preserved file {target} found in Table 3 deletions!"
        print(f"  - Table 3 deletes (IPC / Legacy UI only): {path}")

    # Verify that the actual disk files exist in src-tauri
    workspace_root = "/home/ritwikg/Repository/echo-desktop"
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/lib.rs"))
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/queue/autoplay.rs"))
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/queue/persistence.rs"))
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/download/manager.rs"))
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/download/storage.rs"))
    assert os.path.exists(os.path.join(workspace_root, "src-tauri/src/lyrics/parser.rs"))

    print("\n  => File Preservation across Table 1 and Table 3: VALIDATED.")

if __name__ == "__main__":
    test_flatpak_manifest()
    test_table_preservation()
