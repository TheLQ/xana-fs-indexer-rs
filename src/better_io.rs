use serde::Deserialize;
use serde::Serialize;
use std::os::unix::fs::chown;
use std::os::unix::prelude::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use chrono::{DateTime, NaiveDateTime, Utc};
use xana_commons_rs::{BasicWatch, ProgressWidget, SimpleIoError, SimpleIoMap, SimpleIoResult, LOCALE};
use xana_commons_rs::num_format_re::ToFormattedString;
use xana_commons_rs::tracing_re::{trace};


// 10 - first, seemed fast
// 20 - fast at 2k/second
// 256 - just right for file scanning
pub static DEFAULT_PROGRESS_SPLIT: AtomicUsize = AtomicUsize::new(4096 * 16);

pub fn read_dir_better(root_raw: impl AsRef<Path>) -> SimpleIoResult<Vec<PathBuf>> {
    let mut res = Vec::new();
    let root = root_raw.as_ref();
    for entry in root.read_dir().map_io_err(root)? {
        res.push(entry.map_io_err(root)?.path());
    }
    Ok(res)
}

fn read_dir_with_type_better(
    root_raw: impl AsRef<Path>,
) -> SimpleIoResult<Vec<ScanFileTypeWithPath>> {
    let mut res = Vec::new();
    let root = root_raw.as_ref();
    for entry in root.read_dir().map_io_err(root)? {
        let entry = entry.map_io_err(root)?;
        let child_path = entry.path();

        let std_type = entry.file_type().map_io_err(&child_path)?;
        let filetype = if std_type.is_symlink() {
            let target = std::fs::read_link(&child_path).map_io_err(&child_path)?;
            ScanFileTypeWithPath::Symlink {
                path: child_path,
                target,
            }
        } else if std_type.is_dir() {
            ScanFileTypeWithPath::Dir { path: child_path }
        } else {
            ScanFileTypeWithPath::File { path: child_path }
        };
        res.push(filetype);
    }
    Ok(res)
}

//

pub fn paths_exists_better(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    mut user_results: impl FnMut((PathBuf, ExistsResult)),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        |result: Result<_, ()>| user_results(result.unwrap()),
        |v, output| {
            let exists = if v.exists() {
                ExistsResult::Exists
            } else {
                ExistsResult::Missing
            };
            output.send(OutputNext::ResultOk((v, exists))).unwrap();
        },
    )
}

pub fn read_dirs_better(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    user_results: impl FnMut(Result<(PathBuf, Vec<PathBuf>), (PathBuf, SimpleIoError)>),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        user_results,
        |v, output| match read_dir_better(&v) {
            Ok(children) => {
                output.send(OutputNext::ResultOk((v, children))).unwrap();
            }
            Err(e) => {
                output.send(OutputNext::ResultErr((v, e))).unwrap();
            }
        },
    )
}

pub fn read_dirs_recursive_better(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    user_results: impl FnMut(Result<ScanFileTypeWithPath, (PathBuf, SimpleIoError)>),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        user_results,
        move |v, output| {
            let children = match read_dir_with_type_better(&v) {
                Ok(v) => v,
                Err(e) => {
                    output.send(OutputNext::ResultErr((v, e))).unwrap();
                    return;
                }
            };
            for child_type in children {
                match &child_type {
                    ScanFileTypeWithPath::Dir { path } => {
                        output.send(OutputNext::NewInput(path.clone())).unwrap();
                    }
                    ScanFileTypeWithPath::File { .. } | ScanFileTypeWithPath::Symlink { .. } => {}
                }

                output.send(OutputNext::ResultOk(child_type)).unwrap();
            }
        },
    )
}

pub type RecursiveStatResult = (ScanFileTypeWithPath, ScanStat);

pub fn read_dirs_recursive_stat_better(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    user_results: impl FnMut(Result<RecursiveStatResult, (PathBuf, SimpleIoError)>),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        user_results,
        move |v, output| {
            let children = match read_dir_with_type_better(&v) {
                Ok(v) => v,
                Err(e) => {
                    output.send(OutputNext::ResultErr((v, e))).unwrap();
                    return;
                }
            };
            for child_type in children {
                match &child_type {
                    ScanFileTypeWithPath::Dir { path } => {
                        output.send(OutputNext::NewInput(path.clone())).unwrap();
                    }
                    ScanFileTypeWithPath::File { .. } | ScanFileTypeWithPath::Symlink { .. } => {}
                }

                let scan = match ScanStat::new(&v) {
                    Ok(v) => v,
                    Err(e) => {
                        output.send(OutputNext::ResultErr((v, e))).unwrap();
                        return;
                    }
                };
                output
                    .send(OutputNext::ResultOk((child_type, scan)))
                    .unwrap();
            }
        },
    )
}

pub fn read_file_better(path: impl AsRef<Path>) -> Option<SimpleIoResult<Vec<u8>>> {
    let path = path.as_ref();
    match std::fs::read(path) {
        Ok(content) => Some(Ok(content)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(Err(e).map_io_err(path)),
    }
}

pub fn read_files_better(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    user_results: impl FnMut(Result<(PathBuf, Vec<u8>), (PathBuf, Option<SimpleIoError>)>),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        user_results,
        |v, output| match read_file_better(&v) {
            Some(Ok(data)) => output.send(OutputNext::ResultOk((v, data))).unwrap(),
            Some(Err(e)) => output.send(OutputNext::ResultErr((v, Some(e)))).unwrap(),
            None => output.send(OutputNext::ResultErr((v, None))).unwrap(),
        },
    )
}

pub fn fast_chown_recursive(
    paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    user_id: Option<u32>,
    group_id: Option<u32>,
    user_results: impl FnMut(Result<PathBuf, (PathBuf, SimpleIoError)>),
) {
    easy_thread_pool_mapper(
        paths.into_iter().map(Into::into),
        user_results,
        move |v, output| {
            let children = match read_dir_with_type_better(&v) {
                Ok(v) => v,
                Err(e) => {
                    output.send(OutputNext::ResultErr((v, e))).unwrap();
                    return;
                }
            };
            for child_type in children {
                match child_type {
                    ScanFileTypeWithPath::Symlink { .. } => {
                        // todo: ignore symlinks?
                    }
                    ScanFileTypeWithPath::Dir { path } => {
                        output.send(OutputNext::NewInput(path)).unwrap();
                    }
                    ScanFileTypeWithPath::File { path } => {
                        match chown(&path, user_id, group_id).map_io_err(&path) {
                            Ok(_) => output.send(OutputNext::ResultOk(path)).unwrap(),
                            Err(e) => output.send(OutputNext::ResultErr((path, e))).unwrap(),
                        }
                    }
                }
            }
        },
    )
}

pub enum ExistsResult {
    Exists,
    Missing,
    // IoError(String)
}

fn easy_thread_pool_mapper<Input, ResultOk, ResultErr, M>(
    inputs: impl IntoIterator<Item = Input>,
    mut user_results: impl FnMut(Result<ResultOk, ResultErr>),
    map: M,
) where
    Input: Send + 'static,
    ResultOk: Send + 'static,
    ResultErr: Send + 'static,
    M: (Fn(Input, &std::sync::mpsc::Sender<OutputNext<Input, ResultOk, ResultErr>>))
    + Clone
    + Send
    + 'static,
{
    let watch = BasicWatch::start();
    let num_threads = std::thread::available_parallelism().unwrap();
    assert_eq!(num_threads.get(), 32);

    let (input_sender, input_receiver) = std::sync::mpmc::channel::<Option<Input>>();
    let (output_sender, output_receiver) =
        std::sync::mpsc::channel::<OutputNext<Input, ResultOk, ResultErr>>();

    let mut handles = Vec::new();
    for i in 0..num_threads.get() {
        let input_receiver = input_receiver.clone();
        let output_sender = output_sender.clone();
        let map = map.clone();
        handles.push(
            std::thread::Builder::new()
                .name(format!("xio{i}"))
                .spawn(move || {
                    while let Some(v) = input_receiver.recv().unwrap() {
                        map(v, &output_sender);
                        output_sender.send(OutputNext::InputComplete).unwrap();
                    }
                })
                .unwrap(),
        )
    }

    let mut total_input: usize = 0;
    for input in inputs {
        input_sender.send(Some(input)).unwrap();
        total_input += 1;
    }

    let mut res_ok_total = 0;
    let mut res_err_total = 0;
    let mut total_complete = 0;
    let mut progress = ProgressWidget::new(DEFAULT_PROGRESS_SPLIT.load(Ordering::Relaxed));
    while total_complete < total_input {
        match output_receiver.recv().unwrap() {
            OutputNext::NewInput(v) => {
                total_input += 1;
                input_sender.send(Some(v)).unwrap();
            }
            OutputNext::InputComplete => {
                total_complete += 1;
            }
            OutputNext::ResultOk(r) => {
                res_ok_total += 1;
                user_results(Ok(r))
            }
            OutputNext::ResultErr(r) => {
                res_err_total += 1;
                user_results(Err(r))
            }
        }
        progress.log(total_complete, total_input, |m| trace!("{m}"))
    }
    trace!(
        "Processed {} into {} ok and {} err in {watch}",
        total_input.to_formatted_string(&LOCALE),
        res_ok_total.to_formatted_string(&LOCALE),
        res_err_total.to_formatted_string(&LOCALE),
    );

    for _ in 0..num_threads.into() {
        input_sender.send(None).unwrap();
    }
    for handle in handles {
        handle.join().unwrap();
    }
}

enum OutputNext<Input, ResultOk, ResultErr> {
    NewInput(Input),
    ResultOk(ResultOk),
    ResultErr(ResultErr),
    InputComplete,
}

#[derive(Debug, PartialOrd, Ord, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanFileTypeWithPath {
    Dir { path: PathBuf },
    File { path: PathBuf },
    Symlink { path: PathBuf, target: PathBuf },
}

impl ScanFileTypeWithPath {
    pub fn path(&self) -> &PathBuf {
        match self {
            Self::Dir { path } => path,
            Self::File { path } => path,
            Self::Symlink { path, .. } => path,
        }
    }

    pub fn into_parts(self) -> (PathBuf, ScanFileType) {
        match self {
            Self::Dir { path } => (path, ScanFileType::Dir),
            Self::File { path } => (path, ScanFileType::File),
            Self::Symlink { path, target } => (path, ScanFileType::Symlink { target }),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ScanFileType {
    Dir,
    File,
    Symlink { target: PathBuf },
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug, Clone, Serialize, Deserialize)]
pub struct ScanStat {
    pub created: NaiveDateTime,
    pub modified: NaiveDateTime,
    pub size: u64,
    pub user_id: u32,
    pub group_id: u32,
    pub hard_links: u64,
}

impl ScanStat {
    pub fn new(path: &Path) -> SimpleIoResult<Self> {
        let meta = path.metadata().map_io_err(&path)?;
        Ok(Self {
            created: DateTime::<Utc>::from(meta.created().unwrap()).naive_utc(),
            modified: DateTime::<Utc>::from(meta.modified().unwrap()).naive_utc(),
            size: meta.size(),
            user_id: meta.uid(),
            group_id: meta.gid(),
            hard_links: meta.nlink(),
        })
    }

    pub fn dummy_value() -> Self {
        Self {
            created: DateTime::from_timestamp_secs(0).unwrap().naive_utc(),
            modified: DateTime::from_timestamp_secs(0).unwrap().naive_utc(),
            size: u64::MAX - 10,
            user_id: u32::MAX - 10,
            group_id: u32::MAX - 10,
            hard_links: u64::MAX - 10,
        }
    }
}

pub fn stat_time_micros_from_system(input: SystemTime) -> i64 {
    i64::try_from(input.duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap()
}

pub fn stat_time_micros_from_chrono(input: NaiveDateTime) -> i64 {
    input.and_utc().timestamp_micros()
}

pub fn stat_time_chrono_from_micros(input: i64) -> NaiveDateTime {
    let raw = i64::try_from(input).unwrap_or_else(|_| panic!("failed to parse input '{input}'"));
    DateTime::from_timestamp_nanos(raw).naive_utc()
}

// pub fn recursive_dir_parallel_better(root_raw: impl AsRef<Path>) -> SimpleIoResult<Vec<PathBuf>> {}
//
