use crate::constants::WEB;
use agent360_sdk::ChatSurface;

pub(crate) fn web() -> (String, ChatSurface) {
    (WEB.into(), ChatSurface::Web)
}
