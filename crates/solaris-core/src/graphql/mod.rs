use crate::error::{SolarisError, SolarisResult};
use crate::models::RequestBody;

/// Build a JSON GraphQL request payload from query, optional JSON variables string, and optional operationName.
pub fn build_graphql_payload(
    query: &str,
    variables: Option<&str>,
    operation_name: Option<&str>,
) -> SolarisResult<String> {
    let mut map = serde_json::Map::new();
    map.insert("query".into(), serde_json::Value::String(query.to_string()));

    if let Some(vars) = variables.map(str::trim).filter(|s| !s.is_empty()) {
        let parsed: serde_json::Value = serde_json::from_str(vars).map_err(|e| {
            SolarisError::InvalidInput(format!("Invalid GraphQL variables JSON: {e}"))
        })?;
        if !parsed.is_object() {
            return Err(SolarisError::InvalidInput(
                "GraphQL variables must be a JSON object".into(),
            ));
        }
        map.insert("variables".into(), parsed);
    }

    if let Some(op) = operation_name.map(str::trim).filter(|s| !s.is_empty()) {
        map.insert(
            "operationName".into(),
            serde_json::Value::String(op.to_string()),
        );
    }

    serde_json::to_string(&serde_json::Value::Object(map)).map_err(Into::into)
}

/// Standard GraphQL introspection query for schema explorer.
pub const INTROSPECTION_QUERY: &str = r#"query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types {
      kind
      name
      description
      fields(includeDeprecated: true) {
        name
        description
        args {
          name
          description
          type { kind name ofType { kind name ofType { kind name } } }
          defaultValue
        }
        type { kind name ofType { kind name ofType { kind name } } }
      }
      inputFields {
        name
        description
        type { kind name ofType { kind name } }
      }
      enumValues(includeDeprecated: true) {
        name
        description
      }
    }
  }
}"#;

pub fn introspection_body() -> RequestBody {
    RequestBody::Graphql {
        query: INTROSPECTION_QUERY.to_string(),
        variables: None,
        operation_name: Some("IntrospectionQuery".to_string()),
    }
}
