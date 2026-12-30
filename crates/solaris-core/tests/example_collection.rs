use solaris_core::DiagnosticSeverity;
use solaris_core::collections::load_collection;
use solaris_core::yaml::validate_yaml;
use std::path::Path;

#[test]
fn example_petstore_collection_loads_with_zero_warnings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/petstore-api");
    let loaded = load_collection(&root).expect("examples/petstore-api should load cleanly");
    assert_eq!(loaded.config.info.name, "Petstore API");
    assert!(
        loaded.warnings.is_empty(),
        "Expected zero warnings loading example collection, got: {:?}",
        loaded.warnings
    );
    assert_eq!(loaded.environments.len(), 1);
    assert_eq!(loaded.auth_profiles.len(), 1);
    assert_eq!(loaded.requests.len(), 1);

    // Validate collection.yaml itself produces zero errors/warnings
    let diags = validate_yaml(&loaded.raw_yaml, "collection");
    assert!(
        diags
            .iter()
            .all(|d| d.severity != DiagnosticSeverity::Error),
        "Unexpected collection.yaml errors: {:?}",
        diags
    );
    // Validate example request preserves comments on validation
    let req_yaml = std::fs::read_to_string(root.join("folders/users/get-users.yaml")).unwrap();
    assert!(req_yaml.contains("# Primary endpoint"));
    let req_diags = validate_yaml(&req_yaml, "request");
    assert!(
        req_diags
            .iter()
            .all(|d| d.severity != DiagnosticSeverity::Error),
        "Unexpected request errors: {:?}",
        req_diags
    );
}
