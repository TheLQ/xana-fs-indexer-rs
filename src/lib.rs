#![feature(mpmc_channel)]
#![feature(normalize_lexically)]

mod better_io;
mod compressed_paths;
mod err;
mod id_types;
mod log;

pub use better_io::{
    ExistsResult, RecursiveStatResult, ScanFileType, ScanFileTypeWithPath, ScanStat,
    fast_chown_recursive, paths_exists_better, read_dir_better, read_dirs_recursive_stat_better,
    read_file_better, read_files_better,
};
pub use compressed_paths::{CompNodeType, CompressedPaths};
pub use err::{IndexerError, IndexerErrorKind, IndexerResult};
pub use id_types::FsNodeId;
