//! Only immutable application assets are cached. The OAuth form is unique per request.
use axum::{
    body::Bytes,
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use std::{fs, io, path::Path};

#[derive(Clone)]
pub struct Site {
    loader: Bytes,
    bindings: Bytes,
    wasm: Bytes,
}
impl Site {
    pub fn load() -> io::Result<Option<Self>> {
        let Some(dir) = std::env::var_os("TERMWING_WEB_DIR") else {
            return Ok(None);
        };
        let dir = Path::new(&dir);
        let loader = fs::read(dir.join("start.js"))?.into();
        let bindings = fs::read(dir.join("termwing_web.js"))?.into();
        let wasm = fs::read(dir.join("termwing_web_bg.wasm.gz"))?;
        if !wasm.starts_with(&[0x1f, 0x8b]) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected a gzip compressed GPUI module",
            ));
        }
        Ok(Some(Self {
            loader,
            bindings,
            wasm: wasm.into(),
        }))
    }
    pub fn asset(&self, name: &str) -> Response {
        let (content, mime) = match name {
            "start.js" => (self.loader.clone(), "text/javascript"),
            "termwing_web.js" => (self.bindings.clone(), "text/javascript"),
            "termwing_web_bg.wasm" => (self.wasm.clone(), "application/wasm"),
            _ => return StatusCode::NOT_FOUND.into_response(),
        };
        let mut res = content.into_response();
        let h = res.headers_mut();
        h.insert(header::CONTENT_TYPE, mime.parse().unwrap());
        if mime == "application/wasm" {
            h.insert(header::CONTENT_ENCODING, "gzip".parse().unwrap());
        }
        h.insert(
            header::CACHE_CONTROL,
            "public, max-age=86400, immutable, no-transform"
                .parse()
                .unwrap(),
        );
        res
    }
    pub fn render(&self, flow: Option<&str>) -> Response {
        // flow is a fresh base64url nonce, never user input.
        let form=flow.map(|id| format!(r#"<form hidden id="confirm" action="/authorize" method="post" autocomplete="off">
<input type="hidden" name="flow" value="{id}">
<input type="hidden" id="proof" name="pairing">
</form>"#)).unwrap_or_default();
        Html(include_str!("site.html").replace("{FORM}", &form)).into_response()
    }
}
pub fn connector_url(origin: &str) -> url::Url {
    let mut url = url::Url::parse("https://claude.ai/customize/connectors").unwrap();
    url.query_pairs_mut()
        .append_pair("modal", "add-custom-connector")
        .append_pair("connectorName", "Termwing")
        .append_pair("connectorUrl", &format!("{origin}/mcp"));
    url
}
