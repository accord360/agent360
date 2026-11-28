#[path = "gtm.rs"]
mod gtm_handler;
#[path = "hr.rs"]
mod hr_handler;
pub(crate) use gtm_handler::{GtmFixture, gtm};
pub(crate) use hr_handler::{HrFixture, hr};
