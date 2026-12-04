use crate::auth::Auth;

pub struct App {
    pub auth: Auth,
}

impl App {
    pub fn new(base: impl Into<String>, keys: impl FnMut() -> String + 'static) -> App {
        App { auth: Auth::new(base, keys) }
    }
}
