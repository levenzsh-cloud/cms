use laravel::prelude::*;

use crate::http::handlers::cms;

pub fn routes(route: &mut Router) {
    route.get("/", cms::admin);

    route.fallback(async || laravel::abort(404));
}
