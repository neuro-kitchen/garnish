//! The simplest format, and an example of one: little-endian `f32` values in `<name>.f32`, with
//! their shape in `<name>.f32.json` (`{"dims": [rows, cols]}`).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use garnish_core::Shape;

use crate::{Format, IoError, IoResult, Source};

pub struct RawF32;

impl Format for RawF32 {
    fn name(&self) -> &'static str {
        "raw-f32"
    }

    fn accepts(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e == "f32") && sidecar(path).exists()
    }

    fn open(&self, path: &Path) -> IoResult<Box<dyn Source>> {
        let file_error = |source| IoError::File { path: path.display().to_string(), source };
        let meta = std::fs::read_to_string(sidecar(path)).map_err(file_error)?;
        let shape: Shape = serde_json::from_str(&meta)
            .map_err(|e| IoError::Invalid { path: sidecar(path).display().to_string(), message: e.to_string() })?;
        let file = File::open(path).map_err(file_error)?;
        let bytes = file.metadata().map_err(file_error)?.len();
        if bytes != (shape.len() * 4) as u64 {
            return Err(IoError::Invalid {
                path: path.display().to_string(),
                message: format!("{bytes} bytes, but shape {:?} needs {}", shape.dims, shape.len() * 4),
            });
        }
        Ok(Box::new(RawSource { path: path.to_path_buf(), file, shape }))
    }
}

fn sidecar(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".json");
    PathBuf::from(name)
}

struct RawSource {
    path: PathBuf,
    file: File,
    shape: Shape,
}

impl Source for RawSource {
    fn shape(&self) -> &Shape {
        &self.shape
    }

    fn read(&mut self, start: usize, len: usize) -> IoResult<Vec<f32>> {
        let file_error = |source| IoError::File { path: self.path.display().to_string(), source };
        if start + len > self.shape.len() {
            return Err(IoError::Invalid {
                path: self.path.display().to_string(),
                message: format!("values {start}..{} past the end ({})", start + len, self.shape.len()),
            });
        }
        let mut bytes = vec![0u8; len * 4];
        self.file.seek(SeekFrom::Start((start * 4) as u64)).map_err(file_error)?;
        self.file.read_exact(&mut bytes).map_err(file_error)?;
        Ok(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Formats;

    #[test]
    fn writes_and_reads_back_a_piece() {
        let dir = std::env::temp_dir().join(format!("garnish-io-raw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.f32");
        let values: Vec<f32> = (0..12).map(|i| i as f32 * 0.5).collect();
        std::fs::write(&path, values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        std::fs::write(sidecar(&path), r#"{"dims": [3, 4]}"#).unwrap();

        let mut source = Formats::builtin().open(&path, None).unwrap();
        assert_eq!(source.shape().dims, vec![3, 4]);
        assert_eq!(source.read(4, 4).unwrap(), values[4..8]);
        assert!(source.read(10, 4).is_err(), "past the end is refused");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
