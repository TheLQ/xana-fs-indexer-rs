#![feature(mpmc_channel)]
#![feature(normalize_lexically)]

mod better_io;
mod compressed_paths;
mod id_types;
mod log;
mod err;

pub use better_io:: {
     ScanStat, ScanFileType, ScanFileTypeWithPath,

    read_file_better,
     RecursiveStatResult, read_dirs_recursive_stat_better
};
pub use compressed_paths:: {
    CompressedPaths, CompNodeType
};
pub use id_types::FsNodeId;
pub use err::{IndexerResult, IndexerError, IndexerErrorKind};