//! The app's data source. GraphSpike keeps its maths in Contract, so this
//! answers nothing: the crate exists because the app was created with --rust.

use exact_runner::{DataError, DataSource, Value};

#[derive(Default)]
pub struct GraphSpike;

impl DataSource for GraphSpike {
    fn query(&mut self, source: &str, _args: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}
