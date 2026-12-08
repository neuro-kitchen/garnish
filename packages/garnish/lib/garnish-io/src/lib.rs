//! garnish formats.
//!
//! - [`read_table`] / [`write_table`]: tables (CSV, TSV, Parquet), garnish's data, with their
//!   columns' roles, units and labels in a sidecar (`<table>.columns.json`).
//! - [`open_table`]: the same for a table that may be larger than memory.
//! - [`from_bytes`]: a table from a file's bytes, the one reader in a browser (files, Polars and
//!   mapped tables are off wasm).
//! - [`Format`] / [`Formats`]: array data opened as a [`Source`], read in pieces (the template's
//!   generic formats, for tools that hand garnish arrays rather than tables).
//!
//! A [`Format`] opens a file as a [`Source`] of the base data; [`Formats`] is the registry the front
//! ends open files through. The generic formats are registered by
//! [`Formats::builtin`]; the domain (lienzo's figures) and plugins add theirs with
//! [`Formats::register`], before the generic ones when they are more specific.
//!
//! Formats read in pieces (`read`): a file is never assumed to fit in memory, and a browser page
//! hands over its files the same way (a `Source` over the page's `File`s, in `garnish-engine-web`).

mod bytes;
mod error;
#[cfg(not(target_family = "wasm"))]
mod json;
#[cfg(not(target_family = "wasm"))]
mod open;
#[cfg(not(target_family = "wasm"))]
mod protect;
mod raw;
#[cfg(not(target_family = "wasm"))]
mod tables;
#[cfg(not(target_family = "wasm"))]
mod zarr;

use std::path::Path;

use garnish_core::Shape;

pub use bytes::from_bytes;
pub use error::{IoError, IoResult};
#[cfg(not(target_family = "wasm"))]
pub use open::{open_table, variables, variables_dir};
#[cfg(not(target_family = "wasm"))]
pub use protect::{protect_raw, save_new_table};
pub use raw::RawF32;
#[cfg(not(target_family = "wasm"))]
pub use tables::{TableFormat, columns_path, read_table, write_table};

/// Data opened from a file: its shape, read in pieces.
pub trait Source: Send {
    fn shape(&self) -> &Shape;

    /// `len` values from flat position `start` (row-major over [`Source::shape`]).
    fn read(&mut self, start: usize, len: usize) -> IoResult<Vec<f32>>;
}

/// A file format: whether it can open a path, and opening it.
pub trait Format: Send + Sync {
    /// Short name, as the CLI's `--format` takes it.
    fn name(&self) -> &'static str;

    /// Whether this format reads `path` (by extension, or by looking at its first bytes).
    fn accepts(&self, path: &Path) -> bool;

    fn open(&self, path: &Path) -> IoResult<Box<dyn Source>>;
}

/// The formats the front ends open files with, tried in order.
#[derive(Default)]
pub struct Formats {
    formats: Vec<Box<dyn Format>>,
}

impl Formats {
    /// The generic formats of this crate.
    pub fn builtin() -> Self {
        let mut formats = Self::default();
        for format in Self::builtin_list() {
            formats.register(format);
        }
        formats
    }

    /// The generic formats, for a registry that puts other formats first.
    pub fn builtin_list() -> Vec<Box<dyn Format>> {
        vec![Box::new(RawF32)]
    }

    /// Adds `format` after the ones registered so far.
    pub fn register(&mut self, format: Box<dyn Format>) {
        self.formats.push(format);
    }

    /// Adds `format` before every other, for a format more specific than the generic ones.
    pub fn register_first(&mut self, format: Box<dyn Format>) {
        self.formats.insert(0, format);
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.formats.iter().map(|f| f.name()).collect()
    }

    /// Opens `path` with the first format that accepts it, or the one called `name`.
    pub fn open(&self, path: &Path, name: Option<&str>) -> IoResult<Box<dyn Source>> {
        let format = match name {
            Some(name) => self
                .formats
                .iter()
                .find(|f| f.name() == name)
                .ok_or_else(|| IoError::UnknownFormat { name: name.to_string(), known: self.names().join(", ") })?,
            None => self.formats.iter().find(|f| f.accepts(path)).ok_or_else(|| IoError::NoFormat {
                path: path.display().to_string(),
                known: self.names().join(", "),
            })?,
        };
        format.open(path)
    }
}
