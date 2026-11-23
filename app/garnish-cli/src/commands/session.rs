use std::path::PathBuf;

use clap::{Args, Subcommand};
use garnish::session::{self, Command, Document, Session};

#[derive(Args, Debug)]
pub struct SessionArgs {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand, Debug)]
enum Action {
    /// Write a new, empty session
    New {
        path: PathBuf,
        #[arg(long, default_value = "untitled")]
        name: String,
    },
    /// Print a session (migrated to the current version)
    Show { path: PathBuf },
    /// Apply commands (JSON, one per argument) to a session and save it
    Apply { path: PathBuf, commands: Vec<String> },
}

pub fn run(args: SessionArgs) -> anyhow::Result<()> {
    match args.action {
        Action::New { path, name } => session::save(&Document::new(name), &path)?,
        Action::Show { path } => println!("{}", serde_json::to_string_pretty(&session::open(&path)?)?),
        Action::Apply { path, commands } => {
            let mut session = Session::new(session::open(&path)?);
            for text in commands {
                let command: Command = serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("{text}: {e}"))?;
                session.apply(command)?;
            }
            session::save(session.document(), &path)?;
        }
    }
    Ok(())
}
