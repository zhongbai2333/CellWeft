//! Replace the factory with your own application's `fn(&str) -> Option<Session>`.
#![deny(unsafe_op_in_unsafe_fn)]
cellweft_bridge::export!(cellweft_catalog::application);
