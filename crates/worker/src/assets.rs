use worker::Env;
use worker::wasm_bindgen::JsCast;
use worker::wasm_bindgen_futures::JsFuture;
use worker::web_sys::{Request, Response};

use crate::html_rewriter::JsResult;

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../build-work/worker-assets/editor-routes.rs"
));
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../build-work/worker-versions.rs"
));

pub const TEMPLATE_VERSION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../build-work/worker-assets/template-version"
));
pub const EDITOR_SHELL: &str = "/__cloudink-admin/";

pub fn editor_route(path: &str) -> bool {
    EDITOR_ROUTES.contains(&path)
}

pub async fn fetch(env: &Env, request: &Request) -> JsResult<Response> {
    let binding = env
        .assets("ASSETS")
        .map_err(|error| worker::js_sys::Error::new(&error.to_string()))?;
    let binding = binding.into_rpc::<worker::worker_sys::Fetcher>();
    Ok(JsFuture::from(binding.fetch(request)?)
        .await?
        .unchecked_into())
}
