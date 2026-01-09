use xana_commons_rs::crash_builder;

pub type IndexerResult<T> = Result<T, Box<IndexerError>>;

#[derive(Debug, PartialEq, strum::AsRefStr)]
pub enum IndexerErrorKind {
    SymlinkResolveFailed,
    //
    PostStatFailed,
}

crash_builder!(
    IndexerError,
    IndexerErrorKind,
    diesel_err,
    (extern SimpleIo, xana_commons_rs::SimpleIoError),

);


