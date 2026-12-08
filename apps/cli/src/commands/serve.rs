//! `garnish serve`: garnish's runtime for a folder, served (kitchen-server) to pages and computers:
//! kitchen's runtime API over WebTransport, and Connect, gRPC and gRPC-Web on TCP where UDP is
//! blocked. With `--web <dist>` it also serves garnish's page (apps/desktop/web/build.sh), which
//! then signs in and asks this server for the rows on screen and finished plots. A client pairs
//! once with a code (printed on the terminal only), then comes back with its token. The server's
//! authority is kept in `<data>/.garnish/authority/`.

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, anyhow};
use clap::Args;
use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use kitchen_client::{Caller, Runtime, RuntimeError};
use kitchen_network::auth::Authority;
use kitchen_network::pair::Permission;
use kitchen_server::admin::Running;
use kitchen_server::{Http, Remote, RemoteOptions, Server, ServerOptions};

/// garnish's identity on the wire (`/garnish`, `/garnish-serve.json`, `garnish-token`).
pub const SERVICE: kitchen_network::Service =
    kitchen_network::Service { name: "garnish", alpn: b"garnish-rt/1", pair_alpn: b"garnish-pair/1" };

#[derive(Args, Debug)]
pub struct ServeArgs {
    /// The folder whose tables it serves (raw is never written; saves are new files)
    #[arg(long, default_value = ".")]
    data: PathBuf,
    /// UDP address for WebTransport; the same port on TCP for Connect and the page
    #[arg(long, default_value = "127.0.0.1:4443")]
    bind: SocketAddr,
    /// Names it is reached by (put in its certificate); repeat for more
    #[arg(long)]
    name: Vec<String>,
    /// garnish's built page (apps/desktop/web/dist), served on TCP
    #[arg(long)]
    web: Option<PathBuf>,
    /// Compute threads for ops
    #[arg(long, default_value_t = 2)]
    workers: usize,
}

#[derive(Args, Debug)]
pub struct PairArgs {
    /// The folder `garnish serve` serves (a running server accepts the code at once)
    #[arg(long, default_value = ".")]
    data: PathBuf,
    /// The page's address: its sign-in link is shown too
    #[arg(long)]
    page: Option<String>,
    /// Write the code to a file only you can read (no terminal: a service, a container)
    #[arg(long)]
    out: Option<PathBuf>,
}

/// The authority of the server of `data`: who is paired, and the codes.
fn authority(data: &Path) -> anyhow::Result<Authority> {
    let dir = kitchen_services::project::ProjectLayout::new(data, "garnish").authority_dir();
    Authority::open_or_create(&dir).map_err(|e| anyhow!("{}: {e}", dir.display()))
}

/// `garnish serve-pair`: a new one-time code, on the terminal or in a private file, never in a log.
pub fn pair(args: PairArgs) -> anyhow::Result<()> {
    let has_terminal = std::io::IsTerminal::is_terminal(&std::io::stdout());
    if args.out.is_none() && !has_terminal {
        return Err(anyhow!(
            "no terminal here (a service, or `podman exec` without -it): --out FILE writes the code to a file only you can read"
        ));
    }
    let authority = authority(&args.data)?;
    let code = authority.new_pairing_code(Permission::Control).map_err(|e| anyhow!("{e}"))?.display();
    let mut text = format!("pairing code {code} (once)\n");
    if let Some(page) = &args.page {
        text.push_str(&format!("open         {}/#pair={code}\n", page.trim_end_matches('/')));
    }
    match &args.out {
        Some(path) => private_file(path)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .with_context(|| path.display().to_string())?,
        None => print!("{text}"),
    }
    Ok(())
}

#[derive(Args, Debug)]
pub struct CheckArgs {
    /// The server's WebTransport address (`garnish serve` prints it)
    url: String,
    /// The server's certificate (`garnish serve` prints it)
    #[arg(long)]
    certificate: String,
    /// The file `garnish serve-pair --out` wrote
    #[arg(long)]
    code_file: PathBuf,
    /// A table in the served folder
    #[arg(long)]
    table: String,
}

/// `garnish serve-check`: pairs with a server as a client does, reads a table's first rows, and
/// checks that its keys are refused.
pub fn check(args: CheckArgs) -> anyhow::Result<()> {
    kitchen_network::set_service(SERVICE);
    let certificate_sha256 =
        from_hex(&args.certificate).ok_or_else(|| anyhow!("--certificate is not 64 hex digits"))?;
    let text = std::fs::read_to_string(&args.code_file).with_context(|| args.code_file.display().to_string())?;
    let code = text.split_whitespace().nth(2).ok_or_else(|| anyhow!("no code in {}", args.code_file.display()))?;
    let options = RemoteOptions { url: args.url, certificate_sha256 };
    let (remote, _) = Remote::pair(&options, code, "serve-check").map_err(|e| anyhow!("pairing: {e}"))?;
    let me = Caller::new("serve-check", "cli");
    let none = serde_json::Value::Null;
    let info = remote.open_table(&me, &args.table, none.clone()).map_err(|e| anyhow!("{e}"))?;
    let rows = remote.table_rows(&me, &info.id, &[], 0, 2, none.clone()).map_err(|e| anyhow!("{e}"))?;
    let got = Table::from_ipc(&rows.ipc).map_err(|e| anyhow!("{e}"))?.height() as u64;
    if got != info.rows.min(2) {
        return Err(anyhow!("asked for 2 of {} rows, got {got}", info.rows));
    }
    for hidden in [".garnish/authority/ca.key.pem", "/etc/passwd"] {
        match remote.open_table(&me, hidden, none.clone()) {
            Err(RuntimeError::Forbidden(_)) => {}
            _ => return Err(anyhow!("{hidden} was not refused")),
        }
    }
    println!("paired; {} of {} rows read; files outside refused", got, info.rows);
    Ok(())
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let bytes: Option<Vec<u8>> =
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect();
    bytes.filter(|b| b.len() == 32)
}

/// A new file only this user can read; one that is there is refused (its permissions are its own).
fn private_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// A name for this computer, told to clients.
fn computer_name() -> String {
    ["/etc/hostname", "/proc/sys/kernel/hostname"]
        .iter()
        .find_map(|p| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "garnish".into())
}

pub fn run(args: ServeArgs) -> anyhow::Result<()> {
    kitchen_network::set_service(SERVICE);
    let target = ComputeTarget::Cpu;
    let local = garnish_runtime::served(&args.data, target, args.workers).map_err(|e| anyhow!("{e}"))?;
    let runtime: Arc<dyn Runtime> = Arc::new(local);
    let authority = Arc::new(authority(&args.data)?);
    let layout = kitchen_services::project::ProjectLayout::new(&args.data, "garnish");
    let state_dir = layout.app_dir();
    let _ = layout.ensure();
    // Plain HTTP stays on this computer; on a network the fallback has the authority's TLS
    let http = if args.bind.ip().is_loopback() { Http::Plain } else { Http::Authority };
    let options = ServerOptions {
        bind: args.bind,
        names: args.name.clone(),
        server_name: computer_name(),
        http,
        web_root: args.web.clone(),
    };
    tokio::runtime::Runtime::new().context("the network runtime")?.block_on(async move {
        let server = Server::bind(options, authority.clone(), runtime).map_err(|e| anyhow!("{e}"))?;
        let host = if args.bind.ip().is_unspecified() { "127.0.0.1".to_string() } else { args.bind.ip().to_string() };
        let url = server.url(&host).map_err(|e| anyhow!("{e}"))?;
        let page = server.http_url(&host).map_err(|e| anyhow!("{e}"))?;
        let running = Running {
            addr: page.clone().unwrap_or_else(|| url.clone()),
            certificate_sha256: server.serve_info().certificate_sha256.clone(),
        };
        let _running_guard = running.keep(&state_dir).map_err(|e| anyhow!("{e}"))?;
        eprintln!("garnish serve for {}", args.data.display());
        eprintln!("  webtransport {url}");
        let certificate: String = server.serve_info().certificate_sha256.iter().map(|b| format!("{b:02x}")).collect();
        eprintln!("  certificate  {certificate}");
        if let Some(http) = &page {
            eprintln!("  connect      {http}");
        }
        // A code is a secret: on the terminal only, never in a log; it works once
        if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
            let code = authority.new_pairing_code(Permission::Control).map_err(|e| anyhow!("{e}"))?.display();
            eprintln!("  pairing code {code} (once)");
            if let (Some(http), Some(_)) = (&page, &args.web) {
                eprintln!("  open         {http}/#pair={code}");
            }
        } else {
            eprintln!("  pairing      `garnish serve-pair --data {}` gives a code", args.data.display());
        }
        server.run().await;
        Ok(())
    })
}
