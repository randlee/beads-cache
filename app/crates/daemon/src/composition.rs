//! Application-owned assembly shared by production main and composition tests.
use std::io::Write;
#[cfg(feature = "cron")]
use tokio_util::sync::CancellationToken;

/// Runs the application until its runtime shuts down.
///
/// # Errors
/// Returns the structured runtime failure.
pub async fn run(
    config: &crate::AppConfig,
    transport_name: &sc_transport::AppName,
    observability: &crate::observability::Observability,
) -> Result<(), crate::agent_error::DaemonError> {
    let targets = crate::store_targets(config, transport_name).map_err(|error| {
        crate::agent_error::DaemonError::new(error.code(), error.fact_text(), error.recovery())
    })?;
    #[cfg(feature = "cron")]
    let cron_config = config.cron.clone();
    #[cfg(feature = "cron")]
    let cron_logger = observability.logger();
    #[cfg(feature = "cron")]
    let (worker_tx, worker_rx) = tokio::sync::oneshot::channel::<(
        CancellationToken,
        tokio::task::JoinHandle<Result<(), sc_cron::CronError>>,
    )>();
    #[cfg(feature = "cron")]
    let mut cron_failure: Option<crate::agent_error::DaemonError> = None;
    let builder = sc_runtime::Daemon::builder(transport_name, &config.daemon)
        .logger(observability.logger())
        .stores(move || async move {
            let cache_path = targets.path.clone();
            let stores = crate::open_stores(targets).await?;
            #[cfg(feature = "cron")]
            {
                let opened = crate::cron::open(
                    &cron_config,
                    stores.sqlite_database(),
                    cron_logger,
                    cache_path,
                )
                .map_err(|error| {
                    sc_runtime::RuntimeError::stores_failed(
                        "CRON.STARTUP",
                        error.to_string(),
                        "correct cron configuration and restart the daemon",
                        None,
                    )
                })?;
                let cancel = opened.cancel.clone();
                let worker_cron = opened.cron.clone();
                let worker = tokio::spawn(async move { worker_cron.run(cancel).await });
                let _ = worker_tx.send((opened.cancel, worker));
                Ok(RuntimeStores {
                    stores,
                    cron: opened.cron,
                })
            }
            #[cfg(not(feature = "cron"))]
            Ok(RuntimeStores { stores })
        })
        .routes(|state: RuntimeStores| {
            #[cfg(feature = "cron")]
            {
                crate::routes::router(state.stores).merge(crate::cron::router(state.cron))
            }
            #[cfg(not(feature = "cron"))]
            crate::routes::router(state.stores)
        });

    #[cfg(feature = "cron")]
    {
        let result = builder
            .run_with_cleanup_and_bound(report_bound, || async {
                if let Ok((cancel, worker)) = worker_rx.await {
                    cancel.cancel();
                    match worker.await {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => {
                            cron_failure = Some(crate::agent_error::DaemonError::new(
                                "CRON.WORKER_FAILED",
                                cron_worker_cause(&error),
                                "inspect the cron worker error and restart the daemon",
                            ));
                        }
                        Err(error) => {
                            cron_failure = Some(crate::agent_error::DaemonError::new(
                                "CRON.WORKER_JOIN",
                                error.to_string(),
                                "restart the daemon; the cron worker task did not finish",
                            ));
                        }
                    }
                }
            })
            .await;
        if let Some(error) = cron_failure {
            return Err(error);
        }
        result.map_err(|error| crate::agent_error::runtime_error(&error))
    }
    #[cfg(not(feature = "cron"))]
    {
        builder
            .run_with_cleanup_and_bound(report_bound, || async {})
            .await
            .map_err(|error| crate::agent_error::runtime_error(&error))
    }
}

#[derive(Clone)]
pub(crate) struct RuntimeStores {
    pub(crate) stores: service::Stores,
    #[cfg(feature = "cron")]
    pub(crate) cron: sc_cron::Cron<sc_runtime_db_sqlite::SharedDb>,
}

fn readiness_line(endpoint: &sc_transport::Endpoint) -> String {
    match endpoint {
        sc_transport::Endpoint::Tcp(addr) => format!("listening on http://{addr}"),
        other => format!("listening on {other}"),
    }
}

#[cfg(feature = "cron")]
fn cron_worker_cause(error: &sc_cron::CronError) -> String {
    match error {
        sc_cron::CronError::InvalidCron(text) => format!("invalid cron expression: {text}"),
        sc_cron::CronError::Invoke(error) => error.to_string(),
        sc_cron::CronError::NotFound(id) => format!("schedule {} was not found", id.get()),
        sc_cron::CronError::Storage(error) => error.to_string(),
        sc_cron::CronError::LimitReached { limit } => {
            format!("the schedule limit of {limit} has been reached")
        }
    }
}

fn report_bound(endpoint: sc_transport::Endpoint) {
    println!("{}", readiness_line(&endpoint));
    let _ = std::io::stdout().flush();
}

#[cfg(test)]
mod readiness_tests {
    use super::readiness_line;
    use sc_transport::Endpoint;

    #[test]
    fn reports_bound_tcp_address_and_unix_socket() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        assert_ne!(address.port(), 0);
        assert_eq!(
            readiness_line(&Endpoint::Tcp(address)),
            format!("listening on http://{address}")
        );
        println!("{}", readiness_line(&Endpoint::Tcp(address)));
        assert_eq!(
            readiness_line(&Endpoint::Uds("daemon.sock".into())),
            "listening on uds:daemon.sock"
        );
    }
}
