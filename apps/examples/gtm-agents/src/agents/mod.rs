#[path = "gtm.rs"]
mod gtm_handler;
#[path = "hr.rs"]
mod hr_handler;
mod lead_intake;
pub(crate) use gtm_handler::{GtmFixture, gtm};
pub(crate) use hr_handler::{HrFixture, hr};
pub(crate) use lead_intake::{GroundedGtmProvider, INSTRUCTIONS as GTM_INSTRUCTIONS};
