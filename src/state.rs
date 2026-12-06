use std::sync::Arc;

use crate::auth::JwtValidator;

#[derive(Clone)]
pub struct AppState {
    pub validator: Arc<JwtValidator>,
}

impl AppState {
    pub fn new(validator: JwtValidator) -> Self {
        Self {
            validator: Arc::new(validator),
        }
    }
}
