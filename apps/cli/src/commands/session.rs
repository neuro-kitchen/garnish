//! `garnish session <session.json>`: a session saved by the app, run headless. Each analysis runs
//! through `garnish-pipeline` and each view is drawn as the app draws it (its steps first), so
//! a session reproduces from the command line; the session's `pipeline.json` is written beside.

use std::path::PathBuf;

use anyhow::{Context as _, anyhow};
use clap::Args;
use garnish::io::{protect_raw, read_table, write_table};
use garnish_pipeline::{OpOutput, execute};
use garnish_session::{SessionDoc, builtin_palettes, load_custom_palettes, view_table};

use super::run::target;

#[derive(Args, Debug)]
pub struct SessionArgs {
    /// The session (`session.json`, as the app saves it)
    session: PathBuf,
    /// The table, when not the session's own source (a relative source is read beside the session)
    #[arg(long)]
    table: Option<PathBuf>,
    /// The folder to write into: `a<id>.parquet` per analysis, `view<id>.svg` per view, `figure<id>.svg` per figure, `pipeline.json`
    #[arg(short, long, default_value = "results")]
    output: PathBuf,
    /// Draw the views in the dark theme
    #[arg(long)]
    dark: bool,
    /// Run analyses even when they may not fit in memory
    #[arg(long)]
    anyway: bool,
}

pub fn run(args: SessionArgs) -> anyhow::Result<()> {
    garnish_pipeline::memory::run_anyway(args.anyway);
    let doc = SessionDoc::load(&args.session).map_err(|e| anyhow!(e))?;
    let beside = args.session.parent().map(PathBuf::from).unwrap_or_default();
    let source = match (&args.table, &doc.source) {
        (Some(t), _) => t.clone(),
        (None, Some(s)) => beside.join(s),
        (None, None) => return Err(anyhow!("the session names no table: pass --table")),
    };
    let table = read_table(&source).with_context(|| source.display().to_string())?;
    if args.table.is_none()
        && let Some(why) = doc.source_changed(&source)
    {
        eprintln!("warning: {why}");
    }
    let table = doc.curated(&table).map_err(|e| anyhow!(e))?;
    std::fs::create_dir_all(&args.output)?;
    let target = target();

    let mut failed = 0;
    for a in &doc.analyses {
        if a.provider != "garnish" {
            println!("analysis {}: {} is computed by {}, skipped", a.id, a.title(), a.provider);
            continue;
        }
        match execute(&a.op, &a.params(), &table, target) {
            Ok(OpOutput::Table(t)) => {
                let path = args.output.join(format!("a{}.parquet", a.id));
                protect_raw(&source, &path)?;
                write_table(&t, &path)?;
                println!("analysis {}: {} → {}", a.id, a.title(), path.display());
            }
            Ok(OpOutput::Figure { svg, .. }) => {
                let path = args.output.join(format!("a{}.svg", a.id));
                protect_raw(&source, &path)?;
                std::fs::write(&path, svg)?;
                println!("analysis {}: {} → {}", a.id, a.title(), path.display());
            }
            Err(e) => {
                failed += 1;
                eprintln!("analysis {}: {}: {e}", a.id, a.title());
            }
        }
    }

    // The session's palette, built in or saved beside it
    let mut palettes = builtin_palettes();
    palettes.extend(load_custom_palettes(&beside));
    let palette = palettes.iter().find(|p| p.name == doc.palette).or(palettes.first());
    let colors: Vec<String> = palette.map(|p| p.colors.clone()).unwrap_or_default();
    for view in &doc.views {
        let mut view = view.clone();
        if let Some(p) = palette {
            p.apply_background(&mut view.style);
        }
        let drawn = view_table(&table, &view, target).and_then(|t| {
            view.drawing(&t, args.dark, &colors)
                .and_then(|d| garnish_pipeline::plots::data(&t).and_then(|t| d.svg(&t)).map_err(|e| e.to_string()))
        });
        match drawn {
            Ok(svg) => {
                let path = args.output.join(format!("view{}.svg", view.id));
                protect_raw(&source, &path)?;
                std::fs::write(&path, svg)?;
                println!("view {}: {} → {}", view.id, view.title(), path.display());
            }
            Err(e) => {
                failed += 1;
                eprintln!("view {}: {}: {e}", view.id, view.title());
            }
        }
    }

    for figure in &doc.figures {
        match figure.table(&table, target).and_then(|t| {
            garnish_pipeline::plots::data(&t).and_then(|t| figure.drawing.svg(&t)).map_err(|e| e.to_string())
        }) {
            Ok(svg) => {
                let path = args.output.join(format!("figure{}.svg", figure.id));
                protect_raw(&source, &path)?;
                std::fs::write(&path, svg)?;
                println!("figure {}: {} → {}", figure.id, figure.title, path.display());
            }
            Err(e) => {
                failed += 1;
                eprintln!("figure {}: {}: {e}", figure.id, figure.title);
            }
        }
    }

    let pipeline = args.output.join("pipeline.json");
    protect_raw(&source, &pipeline)?;
    std::fs::write(&pipeline, doc.compile_pipeline().to_json())?;
    println!("{}", pipeline.display());
    if failed > 0 {
        return Err(anyhow!(
            "{failed} of {} analyses, views and figures failed",
            doc.analyses.len() + doc.views.len() + doc.figures.len()
        ));
    }
    Ok(())
}
