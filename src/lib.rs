#![feature(mpmc_channel)]

mod better_io;
mod compressed_paths;
mod id_types;

pub use better_io:: {
    read_dirs_recursive_stat_better, read_dirs_better
};
pub use compressed_paths:: {
    CompressedPaths, IterEntry
};