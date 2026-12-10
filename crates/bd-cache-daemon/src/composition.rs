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
    if let Some(flag) = config.daemon.endpoint_flag.as_deref()
        && let Err(message) = crate::product_endpoint(flag)
    {
        return Err(crate::agent_error::DaemonError::from_library(
            sc_transport::CODE_INVALID_ENDPOINT,
            message,
            "Unix release builds bind a Unix socket; Windows binds tcp:127.0.0.1:0",
        ));
    }
    let targets = crate::store_targets(config, transport_name).map_err(|error| {
        crate::agent_error::DaemonError::from_library(
            error.code(),
            error.fact_text(),
            error.recovery(),
        )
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
            #[cfg(feature = "cron")]
            let fallback_path = targets.path.clone();
            #[cfg(feature = "cron")]
            let prepared = match std::env::var_os("BD_CACHE_REPO") {
                Some(repo) => Some(crate::bdc::prepare(std::path::Path::new(&repo))?),
                None => None,
            };
            #[cfg(feature = "cron")]
            let stores = if let Some(prepared) = &prepared {
                bd_cache_store::prime_identity(
                    &prepared.cache_path,
                    prepared.loaded.identity.clone(),
                );
                crate::open_stores(crate::StoreTargets {
                    path: prepared.cache_path.clone(),
                })
                .await?
            } else {
                crate::open_stores(targets).await?
            };
            #[cfg(not(feature = "cron"))]
            let stores = crate::open_stores(targets).await?;
            #[cfg(feature = "cron")]
            {
                let cache_path = prepared
                    .as_ref()
                    .map(|prepared| prepared.cache_path.clone())
                    .unwrap_or(fallback_path);
                let opened = crate::cron::open(
                    &cron_config,
                    stores.sqlite_database(),
                    cron_logger,
                    cache_path,
                )
                .map_err(|error| {
                    crate::bdc::stores_failed(
                        bd_cache_api::DaemonCode::CronStartup,
                        error.to_string(),
                        "correct cron configuration and restart the daemon",
                    )
                })?;
                let cancel = opened.cancel.clone();
                let worker_cron = opened.cron.clone();
                // A beads daemon starts the scheduler from `cache cron run`,
                // so an on-demand tick is the only holder of the sync lease.
                let beads_daemon = prepared.is_some();
                let worker = tokio::spawn(async move {
                    if beads_daemon {
                        cancel.cancelled().await;
                        Ok(())
                    } else {
                        worker_cron.run(cancel).await
                    }
                });
                let _ = worker_tx.send((opened.cancel.clone(), worker));
                let bdc = match prepared {
                    Some(prepared) => {
                        let db = stores.sqlite_database();
                        let db_for_check = db.clone();
                        let cron = opened.cron.clone();
                        let cron_cancel = opened.cancel.clone();
                        let built = tokio::task::spawn_blocking(move || {
                            crate::bdc::build(db, cron, prepared, cron_cancel)
                        })
                        .await
                        .map_err(|error| {
                            crate::bdc::stores_failed(
                                bd_cache_api::DaemonCode::StoreFailed,
                                error.to_string(),
                                "the cache open task did not finish",
                            )
                        })??;
                        crate::bdc::check_schedule_version(&db_for_check).await?;
                        Some(built)
                    }
                    None => None,
                };
                Ok(RuntimeStores {
                    stores,
                    cron: opened.cron,
                    bdc,
                })
            }
            #[cfg(not(feature = "cron"))]
            Ok(RuntimeStores { stores })
        })
        .routes(|state: RuntimeStores| {
            #[cfg(feature = "cron")]
            {
                let mut router = crate::routes::router(state.stores);
                if let Some(bdc) = state.bdc {
                    router = router.merge(crate::bdc::router(bdc));
                }
                router.merge(crate::cron::router(state.cron))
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
                                bd_cache_api::DaemonCode::CronWorkerFailed,
                                cron_worker_cause(&error),
                                "inspect the cron worker error and restart the daemon",
                            ));
                        }
                        Err(error) => {
                            cron_failure = Some(crate::agent_error::DaemonError::new(
                                bd_cache_api::DaemonCode::CronWorkerJoin,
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
    pub(crate) stores: crate::service::Stores,
    #[cfg(feature = "cron")]
    pub(crate) cron: sc_cron::Cron<sc_runtime_db_sqlite::SharedDb>,
    #[cfg(feature = "cron")]
    pub(crate) bdc: Option<crate::bdc::BdcState>,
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
    // The CLI drops this process's stdout as soon as the socket exists, which
    // can be before this line. `println!` panics on that broken pipe and the
    // daemon dies before it serves the request that was just accepted.
    write_readiness(&mut std::io::stdout(), &endpoint);
    publish_loopback(&endpoint);
}

/// Writes the bound endpoint. A closed stdout is ignored.
fn write_readiness(out: &mut impl Write, endpoint: &sc_transport::Endpoint) {
    let _ = writeln!(out, "{}", readiness_line(endpoint));
    let _ = out.flush();
}

/// Writes `127.0.0.1:<port>` where the CLI and Python look, when this process
/// bound loopback TCP and `BD_CACHE_ENDPOINT_FILE` names the file. A Unix
/// socket bind writes nothing.
fn publish_loopback(endpoint: &sc_transport::Endpoint) {
    let sc_transport::Endpoint::Tcp(addr) = endpoint else {
        return;
    };
    if addr.ip() != std::net::Ipv4Addr::LOCALHOST {
        return;
    }
    let Some(path) = std::env::var_os("BD_CACHE_ENDPOINT_FILE") else {
        return;
    };
    let path = std::path::PathBuf::from(path);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{addr}\n"));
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

    #[test]
    fn a_closed_stdout_does_not_stop_the_readiness_line() {
        struct Closed;
        impl std::io::Write for Closed {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "closed",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "closed",
                ))
            }
        }
        super::write_readiness(&mut Closed, &Endpoint::Uds("daemon.sock".into()));
    }
}
