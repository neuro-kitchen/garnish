//! `garnish serve`: garnish's runtime for a folder, served (kitchen-server) to pages and computers:
//! kitchen's runtime API over WebTransport, and Connect, gRPC and gRPC-Web on TCP where UDP is
//! blocked. With `--web <dist>` it also serves garnish's page (apps/desktop/web/build.sh), which
//! then signs in and asks this server for the rows on screen and finished plots. A client pairs
//! once with a code (printed on the terminal only), then comes back with its token. The server's
//! authority is kept in `<data>/.garnish/authority/`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context as _, anyhow};
use clap::Args;
use garnish_core::compute::ComputeTarget;
use kitchen_client::Runtime;
use kitchen_network::auth::Authority;
use kitchen_network::pair::Permission;
use kitchen_server::{Http, Server, ServerOptions};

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
    let target = ComputeTarget::Cpu;
    let local = garnish_runtime::local(&args.data, target, args.workers).map_err(|e| anyhow!("{e}"))?;
    let runtime: Arc<dyn Runtime> = Arc::new(local);
    let dir = args.data.join(".garnish").join("authority");
    let authority = Arc::new(Authority::open_or_create(&dir).map_err(|e| anyhow!("{}: {e}", dir.display()))?);
    // Plain HTTP stays on this computer; on a network the fallback has the authority's TLS
    let http = if args.bind.ip().is_loopback() { Http::Plain } else { Http::Authority };
    let options = ServerOptions { bind: args.bind, names: args.name.clone(), server_name: computer_name(), http, web_root: args.web.clone() };
    tokio::runtime::Runtime::new().context("the network runtime")?.block_on(async move {
        let server = Server::bind(options, authority.clone(), runtime).map_err(|e| anyhow!("{e}"))?;
        let host = if args.bind.ip().is_unspecified() { "127.0.0.1".to_string() } else { args.bind.ip().to_string() };
        eprintln!("garnish serve for {}", args.data.display());
        eprintln!("  webtransport {}", server.url(&host).map_err(|e| anyhow!("{e}"))?);
        let page = server.http_url(&host).map_err(|e| anyhow!("{e}"))?;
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
        }
        server.run().await;
        Ok(())
    })
}
