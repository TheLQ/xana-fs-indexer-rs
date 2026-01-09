#![feature(mpmc_channel)]
#![feature(normalize_lexically)]

mod better_io;
mod compressed_paths;
mod id_types;
mod log;
mod err;

pub use better_io:: {
     ScanStat, ScanFileType, ScanFileTypeWithPath,
    stat_time_chrono_from_128,
    stat_time_u128_from_chrono, read_file_better
};
pub use compressed_paths:: {
    CompressedPaths, CompNodeType
};
pub use id_types::FsNodeId;