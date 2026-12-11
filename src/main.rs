mod auth;
mod files;
mod jobs;
mod tools;
mod worker;
use rmcp::{
    ServiceExt,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use std::{
    env, fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    sync::Arc,
};
type Error = Box<dyn std::error::Error>;

fn database() -> Result<rusqlite::Connection, Error> {
    let state = env::var_os("TERMWING_STATE")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".termwing")))
        .ok_or("Set TERMWING_STATE")?;
    fs::create_dir_all(&state)?;
    let meta = fs::symlink_metadata(&state)?;
    if !meta.is_dir()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.permissions().mode() & 0o077 != 0
    {
        return Err("Use a private state directory owned by the service user (0700)".into());
    }
    Ok(auth::open(&state.join("auth.sqlite"))?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let action = env::args().nth(1).unwrap_or_default();
    if matches!(action.as_str(), "help" | "--help" | "-h" | "") {
        println!(
            "Termwing {}\nUsage: termwing stdio | serve | pair | connect | revoke\nHTTP: set TERMWING_ORIGIN, TERMWING_WORKSPACE, TERMWING_STATE and optionally TERMWING_PORT or TERMWING_SOCKET.\nNever expose a shell running as a privileged user.",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if action == "--version" {
        println!("termwing {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if unsafe { libc::geteuid() } == 0 {
        return Err("Run as an unprivileged user".into());
    }
    unsafe {
        libc::umask(0o077);
    }
    if action == "__worker" {
        return worker::shell();
    }
    let work = env::var_os("TERMWING_WORKSPACE")
        .map(PathBuf::from)
        .unwrap_or(env::current_dir()?)
        .canonicalize()?;
    let port = env::var("TERMWING_PORT")
        .unwrap_or_else(|_| "47743".into())
        .parse::<u16>()?;
    let issuer = env::var("TERMWING_ORIGIN").unwrap_or_else(|_| format!("http://127.0.0.1:{port}"));
    match action.as_str() {
        "stdio" => {
            tools::Tools::new(&work)?
                .serve(rmcp::transport::stdio())
                .await?
                .waiting()
                .await?;
        }
        "pair" => println!("{}", auth::pair(&database()?)?),
        "revoke" => {
            auth::revoke(&database()?)?;
            println!(
                "Revoked all tokens, pending codes and pairing grants. Stop the service to terminate existing jobs."
            );
        }
        "connect" => {
            let mut link = url::Url::parse("https://claude.ai/customize/connectors")?;
            link.query_pairs_mut()
                .append_pair("modal", "add-custom-connector")
                .append_pair("connectorName", "Termwing")
                .append_pair("connectorUrl", &format!("{issuer}/mcp"));
            println!("{link}");
        }
        "serve" => {
            let auth = auth::Auth::new(database()?, issuer.clone())?;
            let tools = tools::Tools::new(&work)?;
            let config = StreamableHttpServerConfig::default()
                .with_legacy_session_mode(false)
                .with_json_response(true)
                .with_sse_keep_alive(None)
                .with_max_request_body_bytes(2 * 1024 * 1024)
                .with_allowed_hosts([issuer.split_once("://").unwrap().1.to_owned()])
                .with_allowed_origins([issuer.clone(), "https://claude.ai".into()]);
            let mcp = StreamableHttpService::new(
                move || Ok(tools.clone()),
                Arc::new(LocalSessionManager::default()),
                config,
            );
            let routes = auth.routes(axum::Router::new().route_service("/mcp", mcp));
            if let Some(socket) = env::var_os("TERMWING_SOCKET") {
                let listener = tokio::net::UnixListener::bind(&socket)?;
                fs::set_permissions(socket, fs::Permissions::from_mode(0o660))?;
                axum::serve(listener, routes).await?;
            } else {
                let listener =
                    tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
                axum::serve(listener, routes).await?;
            }
        }
        _ => return Err("Unknown command. See termwing --help".into()),
    }
    Ok(())
}
