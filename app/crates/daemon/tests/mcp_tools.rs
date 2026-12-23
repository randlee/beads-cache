//! The generated MCP surface and HTTP schemas come from the same typed ops.

#[test]
fn mcp_tools_are_exactly_the_typed_admin_and_cron_operations() {
    let (_, tools) = daemon::ops::describe().unwrap();
    let got: Vec<_> = tools
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    let mut ops = api_types::ADMIN_OPS.to_vec();
    #[cfg(feature = "cron")]
    ops.extend([
        api_types::CRON_ADD,
        api_types::CRON_LIST,
        api_types::CRON_REMOVE,
        api_types::CRON_ENABLE,
        api_types::CRON_DISABLE,
        api_types::CRON_TRIGGER,
    ]);
    let mut want: Vec<_> = ops.iter().map(sc_command::tool_name).collect();
    want.sort();
    assert_eq!(got, want);
    let resolve = tools
        .iter()
        .find(|t| t["name"] == "cache_conflicts_resolve")
        .unwrap();
    assert!(
        resolve["inputSchema"]["properties"]
            .get("row_file")
            .is_none()
    );
    assert!(resolve["inputSchema"]["properties"].get("merged").is_some());
}
