//! What is written to the log, which goes to the terminal that Onyx was started from.
//!
//! `ONYX_LOG` decides if it is set. Otherwise only warnings are written, until the user asks
//! for more in the settings.

use std::sync::atomic::{AtomicBool, Ordering};

use env_logger::{Env, Logger};
use log::{LevelFilter, Log, Metadata, Record};

static IS_DETAILED: AtomicBool = AtomicBool::new(false);

struct Lines {
    usual: Logger,
    detailed: Logger,
}

impl Lines {
    fn now(&self) -> &Logger {
        if IS_DETAILED.load(Ordering::Relaxed) {
            &self.detailed
        } else {
            &self.usual
        }
    }
}

impl Log for Lines {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.now().enabled(metadata)
    }

    fn log(&self, record: &Record<'_>) {
        self.now().log(record);
    }

    fn flush(&self) {
        self.now().flush();
    }
}

/// Has to come first in the process.
pub(crate) fn init() {
    let logger = |usual| {
        let env = Env::new().filter_or("ONYX_LOG", usual);
        env_logger::Builder::from_env(env).build()
    };
    let lines = Lines {
        usual: logger("warn"),
        detailed: logger("warn,onyx=debug"),
    };
    // Fails only if somebody else writes the log already.
    if log::set_boxed_logger(Box::new(lines)).is_ok() {
        set_detailed(false);
    }
}

/// Whether to write more from now on.
pub(crate) fn set_detailed(detailed: bool) {
    IS_DETAILED.store(detailed, Ordering::Relaxed);
    // What is filtered here costs nothing at all.
    let is_named = std::env::var_os("ONYX_LOG").is_some();
    log::set_max_level(if detailed || is_named {
        LevelFilter::Trace
    } else {
        LevelFilter::Warn
    });
}
