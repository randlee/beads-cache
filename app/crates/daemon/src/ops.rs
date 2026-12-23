//! The generated application's operation registration.

use sc_command::{Built, ErrorKind, OpError, Ops, Surfaces};
use serde_json::{Value, json};
use service::Stores;

const fn surfaces() -> Surfaces {
    if crate::MCP_ENABLED {
        Surfaces::ALL
    } else {
        Surfaces::ALL.without_mcp()
    }
}

/// Registers each enabled operation once and returns the native HTTP and MCP routers.
///
/// # Errors
///
/// Returns an operation error if the registration names conflict.
pub fn build(
    stores: Stores,
    #[cfg(feature = "cron")] cron: Option<crate::cron::Scheduler>,
) -> Result<Built<crate::Server>, OpError> {
    registrations(
        Binding::Live(stores),
        #[cfg(feature = "cron")]
        cron.map(Binding::Live),
    )
}

/// Describes the enabled HTTP routes and MCP tools without opening stores.
///
/// # Errors
/// Returns an operation error if the registration names conflict.
pub fn describe() -> Result<(utoipa::openapi::OpenApi, Vec<Value>), OpError> {
    let built = registrations(
        Binding::Describe,
        #[cfg(feature = "cron")]
        Some(Binding::Describe),
    )?;
    let mut openapi = built.http.get_openapi().clone();
    openapi.merge(crate::routes::ready_openapi());
    let mut tools = built.tools.list_all();
    tools.sort_by(|left, right| left.name.cmp(&right.name));
    let tools = tools
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "inputSchema": tool.input_schema,
            })
        })
        .collect();
    Ok((openapi, tools))
}

#[derive(Clone)]
pub(crate) enum Binding<T> {
    Live(T),
    Describe,
}

macro_rules! bind {
    ($binding:expr, $handler:expr) => {
        ({
            let binding = $binding.clone();
            move |request| {
                let binding = binding.clone();
                async move {
                    let Binding::Live(state) = binding else {
                        return Err(OpError::from_code(
                            ErrorKind::Internal,
                            "OPS.BINDING_MISSING",
                            "the operation was built for API description only",
                        ));
                    };
                    ($handler)(state, request).await
                }
            }
        })
    };
}

fn registrations(
    _stores: Binding<Stores>,
    #[cfg(feature = "cron")] cron: Option<Binding<crate::cron::Scheduler>>,
) -> Result<Built<crate::Server>, OpError> {
    let mut ops = Ops::new();
    register_cache(&mut ops);
    #[cfg(feature = "cron")]
    if let Some(scheduler) = cron {
        register_cron(&mut ops, scheduler);
    }
    let built = ops.build()?;
    Ok(built)
}

fn register_cache(ops: &mut Ops<crate::Server>) {
    use api_types::{
        CACHE_CONFLICTS_LIST, CACHE_CONFLICTS_RESOLVE, CACHE_CONFLICTS_SHOW, CACHE_OUTBOX_LIST,
        CACHE_SCOPES_ADD, CACHE_SCOPES_LIST, CACHE_SCOPES_REMOVE, CACHE_SYNC_RUN,
    };
    use service::admin;
    ops.add(CACHE_SCOPES_LIST, surfaces(), admin::scopes_list)
        .add(CACHE_SCOPES_ADD, surfaces(), admin::scopes_add)
        .add(CACHE_SCOPES_REMOVE, surfaces(), admin::scopes_remove)
        .add(CACHE_SYNC_RUN, surfaces(), admin::sync_run)
        .add(CACHE_OUTBOX_LIST, surfaces(), admin::outbox_list)
        .add(CACHE_CONFLICTS_LIST, surfaces(), admin::conflicts_list)
        .add(CACHE_CONFLICTS_SHOW, surfaces(), admin::conflicts_show)
        .add(
            CACHE_CONFLICTS_RESOLVE,
            surfaces(),
            admin::conflicts_resolve,
        );
}

#[cfg(feature = "cron")]
pub(crate) fn register_cron(
    ops: &mut Ops<crate::Server>,
    scheduler: Binding<crate::cron::Scheduler>,
) {
    use crate::cron;
    use api_types::{CRON_ADD, CRON_DISABLE, CRON_ENABLE, CRON_LIST, CRON_REMOVE, CRON_TRIGGER};

    ops.add(CRON_ADD, surfaces(), bind!(scheduler, cron::add))
        .add(CRON_LIST, surfaces(), bind!(scheduler, cron::list))
        .add(CRON_REMOVE, surfaces(), bind!(scheduler, cron::remove))
        .add(CRON_ENABLE, surfaces(), bind!(scheduler, cron::enable))
        .add(CRON_DISABLE, surfaces(), bind!(scheduler, cron::disable))
        .add(CRON_TRIGGER, surfaces(), bind!(scheduler, cron::trigger));
}

#[cfg(test)]
mod tests {
    #[test]
    fn ops_build_succeeds() {
        let (openapi, tools) = super::describe().expect("all enabled operations register together");
        assert!(
            openapi
                .paths
                .paths
                .keys()
                .all(|path| !path.contains("widget"))
        );
        assert!(
            tools
                .iter()
                .all(|tool| !tool["name"].as_str().unwrap_or_default().contains("widget"))
        );
    }
}
