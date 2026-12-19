#![warn(missing_docs)]
#![doc = include_str!("../README.md")]

mod core;

#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "serde")]
    pub use serde;
    pub use tokio;
    pub use tokio_util;
    #[cfg(feature = "tracing")]
    pub use tracing;
}

#[doc(inline)]
pub use tokio_fsm_macros::*;

#[cfg(feature = "serde")]
#[doc(hidden)]
#[macro_export]
macro_rules! __tokio_fsm_serde_derive {
    ($($t:tt)*) => {
        #[derive(::tokio_fsm::__private::serde::Serialize, ::tokio_fsm::__private::serde::Deserialize)]
        $($t)*
    };
}

#[cfg(not(feature = "serde"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __tokio_fsm_serde_derive {
    ($($t:tt)*) => {
        compile_error!("`#[fsm(serde = true)]` requires enabling the `serde` feature on the `tokio-fsm` dependency");
        $($t)*
    };
}

#[doc(inline)]
pub use crate::core::*;
