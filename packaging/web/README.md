# Hosting LoopCraft for the web

`loopcraft-web-<version>.zip` (from the GitHub release, or `packaging/web/package.sh`) holds a
static site in `loopcraft-web-<version>/`:

| File | What it is |
|---|---|
| `index.html` | The page. It loads everything through relative URLs. |
| `loopcraft-web-<hash>.js` | wasm-bindgen glue (generated, ES module) |
| `loopcraft-web-<hash>_bg.wasm` | The app |
| `favicon-<hash>.svg` | The app icon |
| `_headers`, `.htaccess` | Sample header rules for Netlify/Cloudflare Pages and Apache |

There is no server-side code and no hand-written JavaScript. Upload the folder's contents anywhere
that serves static files. What the web build can and can't do yet is in `docs/web.md`.

## Any path works

All URLs in `index.html` are relative (`public_url = "./"` in `apps/loopcraft-web/Trunk.toml`),
so the site works at a domain root (`https://example.com/`), under a prefix
(`https://example.com/tools/loopcraft/`) and from a CDN bucket. The asset names carry a content
hash, so they can be cached forever. Only `index.html` needs revalidation.

`package.sh` fails the build if the `.wasm` grows past 24 MiB: Cloudflare Pages and Workers reject
any single file over 25 MiB, and other hosts have similar caps.

## Required server settings

- **MIME type:** serve `.wasm` as `application/wasm`. Browsers refuse to stream-compile it under
  any other type, and the app then loads slowly or not at all. Serve `.js` as `text/javascript`.
  Most hosts already do both. For nginx, check that `mime.types` has `application/wasm wasm;`.
- **Compression:** turn on gzip or Brotli for `.wasm`, `.js` and `.html`. You can also
  precompress (`brotli -k *.wasm`) and let the server send `Content-Encoding: br`.
- **Caching:** `Cache-Control: public, max-age=31536000, immutable` on the hashed `.wasm` and
  `.js` files, and `no-cache` on `index.html`.
- **HTTPS:** WebGPU only works in a secure context, which means `https://` or
  `http://localhost`. Over plain HTTP elsewhere, the app falls back to WebGL2.
- **No special isolation headers:** LoopCraft doesn't use `SharedArrayBuffer`, so it doesn't
  need `Cross-Origin-Opener-Policy` or `Cross-Origin-Embedder-Policy`.

nginx example:

```nginx
location /loopcraft/ {
    types { application/wasm wasm; text/javascript js; text/html html; image/svg+xml svg; }
    gzip on;
    gzip_types application/wasm text/javascript text/html;
    location ~* \.(wasm|js)$ { add_header Cache-Control "public, max-age=31536000, immutable"; }
    location ~* index\.html$ { add_header Cache-Control "no-cache"; }
}
```

Local test: `python3 -m http.server 8765` inside the folder, then open http://localhost:8765/.

## Embedding in a page (iframe)

```html
<iframe
  src="https://example.com/loopcraft/"
  title="LoopCraft"
  style="width: 100%; height: 720px; border: 0;"
  allow="fullscreen; autoplay"
  allowfullscreen>
</iframe>
```

- The app fills the iframe and follows its size, so size the iframe and not the app.
- Sound starts after the first click or key press inside the iframe (browsers require a user
  gesture); `allow="autoplay"` lets a cross-origin iframe play at all.
- Keyboard shortcuts go to the iframe after the user clicks into it, as with any embedded app.
- Sandboxed iframes need at least `sandbox="allow-scripts allow-same-origin"`.
- Don't send `X-Frame-Options: DENY` or a `frame-ancestors` CSP that excludes the embedding page.

## URL flags

| Flag | Effect |
|---|---|
| *(none)* | An empty project |
| `?demo` | Opens the built-in demo song |

LoopCraft renders with wgpu: **WebGPU** when the browser has it, **WebGL2** otherwise. A browser
with neither gets a message in place of the app.
