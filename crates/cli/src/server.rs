use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use yio_project::{Project, read_json, write_file};

const PORT_BASE: u16 = 41000;
const PORT_SPAN: u16 = 1000;

#[derive(serde::Serialize, serde::Deserialize)]
struct ServerInfo {
    pid: u32,
    port: u16,
    token: String,
    workspace: String,
}

fn record(project: &Project) -> PathBuf {
    project.session.join(".yio/preview.json")
}
fn status(info: &ServerInfo, reused: bool) -> Value {
    json!({"url":format!("http://127.0.0.1:{}",info.port),"pid":info.pid,"port":info.port,"workspace":info.workspace,"reused":reused})
}
fn running(project: &Project) -> Option<ServerInfo> {
    let info: ServerInfo = read_json(&record(project)).ok()?;
    let body = ping(&info)?;
    (body["token"].as_str() == Some(&info.token) && info.workspace == ui_string(&project.ui))
        .then_some(info)
}
fn ui_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn start(project: &Project, port: Option<u16>, idle: u64) -> Result<Value, String> {
    let _guard = project.lock()?;
    if let Some(info) = running(project) {
        return Ok(status(&info, true));
    }
    let mut command =
        std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command.arg("--root").arg(&project.game).args([
        "preview",
        "--worker",
        "--idle-timeout",
        &idle.to_string(),
    ]);
    if let Some(port) = port {
        command.args(["--port", &port.to_string()]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // A pipe captured by the calling editor must reach EOF when this launcher exits.
        // Redirecting the child's stdio alone leaves the original Windows handles inheritable.
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetStdHandle(id: u32) -> *mut std::ffi::c_void;
            fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
        }
        for id in [-10i32, -11, -12] {
            unsafe { SetHandleInformation(GetStdHandle(id as u32), 1, 0) };
        }
        command.creation_flags(0x08000000);
    }
    let log = std::fs::File::create(project.session.join(".yio/preview.log"))
        .map_err(|e| e.to_string())?;
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| e.to_string())?;
    for _ in 0..100 {
        if let Some(info) = running(project) {
            return Ok(status(&info, false));
        }
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Err(format!(
        "preview failed to start; see {}",
        project.session.join(".yio/preview.log").display()
    ))
}

pub fn stop(project: &Project) -> Result<Value, String> {
    let _guard = project.lock()?;
    let Some(info) = running(project) else {
        return Ok(json!({"stopped":true,"running":false}));
    };
    request_shutdown(&info);
    for _ in 0..60 {
        if ping(&info).is_none() {
            return Ok(json!({"stopped":true,"pid":info.pid}));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("preview did not acknowledge shutdown".into())
}

pub fn worker(project: &Project, port: Option<u16>, idle: u64) -> Result<Value, String> {
    let ws = project.manifest()?;
    let listener = bind_listener(&project.ui, port)?;
    let info = ServerInfo {
        pid: std::process::id(),
        port: listener.local_addr().map_err(|e| e.to_string())?.port(),
        token: new_token(),
        workspace: ui_string(&project.ui),
    };
    let state = record(project);
    let fonts_css = build_fonts_css(&project.ui, &ws.fonts);
    let shared = Arc::new(Shared {
        ui: project.ui.clone(),
        ws,
        fonts_css,
        token: info.token.clone(),
        last_request: Mutex::new(Instant::now()),
        shutdown: AtomicBool::new(false),
    });
    write_file(&state, &serde_json::to_vec(&info).unwrap(), true)?;
    let serving = Arc::clone(&shared);
    std::thread::spawn(move || accept_loop(listener, serving));
    while !shared.shutdown.load(Ordering::SeqCst)
        && (idle == 0
            || shared
                .last_request
                .lock()
                .map(|t| t.elapsed().as_secs() < idle)
                .unwrap_or(false))
    {
        std::thread::sleep(Duration::from_millis(100));
    }
    if read_json::<ServerInfo>(&state).is_ok_and(|v| v.token == info.token) {
        let _ = std::fs::remove_file(state);
    }
    Ok(json!({"stopped":true}))
}

fn fnv1a(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn bind_listener(ui: &Path, explicit: Option<u16>) -> Result<TcpListener, String> {
    if let Some(p) = explicit {
        return TcpListener::bind(("127.0.0.1", p)).map_err(|e| {
            format!("bind 127.0.0.1:{p}: {e}（端口被占？`yio preview --port <n>` 换端口）")
        });
    }
    let base = PORT_BASE + (fnv1a(&ui_string(ui)) % u32::from(PORT_SPAN)) as u16;
    let mut last_err = String::new();
    for i in 0..PORT_SPAN {
        let port = PORT_BASE + (base - PORT_BASE + i) % PORT_SPAN;
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => return Ok(l),
            Err(e) => last_err = format!("bind 127.0.0.1:{port}: {e}"),
        }
    }
    Err(format!(
        "no free port in {PORT_BASE}..{}: {last_err}",
        PORT_BASE + PORT_SPAN - 1
    ))
}

// ---------------------------------------------------------------------------
// 进程工具（属主追踪 / 强杀）——Windows 主平台，尽力而为
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    h.write_u64(Instant::now().elapsed().as_nanos() as u64);
    format!("{:016x}", h.finish())
}

// ---------------------------------------------------------------------------
// HTTP server（手搓最小实现：GET/HEAD/POST-shutdown，Connection: close）
// ---------------------------------------------------------------------------

struct Shared {
    ui: PathBuf,
    ws: yio_project::Manifest,
    token: String,
    /// 启动时按 ws.fonts 生成的字体样式（#104，快照语义与 ws 一致：改 fonts
    /// 段重启 preview 生效）。空 = 工作区无可注入字体。
    fonts_css: String,
    last_request: Mutex<Instant>,
    shutdown: AtomicBool,
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || handle_conn(stream, &shared));
    }
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn handle_conn(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let Some(req) = read_request(&mut stream) else {
        return;
    };
    let resp = route(&req, shared);
    *shared
        .last_request
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Instant::now();
    let _ = write_response(&mut stream, &req, resp);
}

/// 读到头部结束（\r\n\r\n）+ 有 Content-Length 时把 body 读完（否则对端可能
/// 收 RST 而非响应）。上限 64KB 头 / 1MB body，防恶意/异常连接占内存。
fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(pos) = find_subsequence(&buf, b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let content_length: usize = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    if content_length > 1024 * 1024 {
        return None;
    }
    let mut body_read = buf.len() - head_end - 4;
    while body_read < content_length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body_read += n;
    }
    Some(Request {
        method,
        path,
        headers,
    })
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

struct Response {
    status: u16,
    reason: &'static str,
    content_type: String,
    body: Vec<u8>,
    /// 工作区静态资产的 revalidate 缓存（#96）：`no-cache` + `Last-Modified`。
    /// None = 恒 no-store（HTML 注入产物与内嵌资产：注入内容依赖外部文件存在性，
    /// 不能按 mtime 复用）。
    last_modified: Option<String>,
}

impl Response {
    fn new(
        status: u16,
        reason: &'static str,
        content_type: impl Into<String>,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            status,
            reason,
            content_type: content_type.into(),
            body: body.into(),
            last_modified: None,
        }
    }
    fn json(status: u16, reason: &'static str, value: serde_json::Value) -> Self {
        Self::new(status, reason, "application/json", value.to_string())
    }
    fn text(status: u16, reason: &'static str, msg: &str) -> Self {
        Self::new(status, reason, "text/plain; charset=utf-8", msg.to_string())
    }
}

fn write_response(stream: &mut TcpStream, req: &Request, resp: Response) -> std::io::Result<()> {
    // #96：静态资产 revalidate 化——no-store 会让 25MB 级工作区字体在每次导航
    // 全量重传，把 @font-face `font-display: block` 的隐形文字窗拉成常态（布局
    // 占位在、字形不画、!important 救不了——非级联问题）。no-cache + Last-Modified
    // + 304 保持「每次校验、改动即刻生效」的活文件语义，只免重传。
    let (status, reason, extra) = if resp.status == 304 {
        let lm = resp.last_modified.as_deref().unwrap_or_default();
        (
            304,
            "Not Modified",
            format!("Cache-Control: no-cache\r\nLast-Modified: {lm}\r\n"),
        )
    } else if let Some(lm) = resp.last_modified {
        (
            resp.status,
            resp.reason,
            format!("Cache-Control: no-cache\r\nLast-Modified: {lm}\r\n"),
        )
    } else {
        (
            resp.status,
            resp.reason,
            "Cache-Control: no-store\r\n".to_string(),
        )
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
        resp.content_type,
        resp.body.len()
    );
    stream.write_all(head.as_bytes())?;
    if req.method != "HEAD" && resp.status != 304 {
        stream.write_all(&resp.body)?;
    }
    stream.flush()
}

fn route(req: &Request, shared: &Shared) -> Response {
    // Host 白名单：防 DNS rebinding（恶意域名解析到 127.0.0.1 后同源读内容）。
    let host_ok = req
        .header("host")
        .map(|h| {
            let bare = h.rsplit_once(':').map(|(a, _)| a).unwrap_or(h);
            bare == "127.0.0.1" || bare == "localhost" || bare == "[::1]"
        })
        .unwrap_or(false);
    if !host_ok {
        return Response::text(403, "Forbidden", "bad Host (preview binds 127.0.0.1 only)");
    }
    let path = percent_decode(req.path.split('?').next().unwrap_or(""));

    match (req.method.as_str(), path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") | ("HEAD", "/") => {
            Response::new(200, "OK", "text/html; charset=utf-8", shell::INDEX)
        }
        ("GET", "/shell/app.js") | ("HEAD", "/shell/app.js") => {
            Response::new(200, "OK", "text/javascript", shell::APP_JS)
        }
        ("GET", "/shell/style.css") | ("HEAD", "/shell/style.css") => {
            Response::new(200, "OK", "text/css", shell::STYLE_CSS)
        }
        // A 层库路由（#92）：boot 自动注入引这里；工作区 B 层脚本 import 这些
        // 绝对 URL——内容嵌在二进制里，与 CLI 版本天然同版本。
        (m, p) if p.starts_with("/yio-preview/lib/") && (m == "GET" || m == "HEAD") => {
            match p.rsplit('/').next().unwrap_or("") {
                "boot.js" => {
                    Response::new(200, "OK", "text/javascript; charset=utf-8", simlib::BOOT_JS)
                }
                "expand.js" => Response::new(
                    200,
                    "OK",
                    "text/javascript; charset=utf-8",
                    simlib::EXPAND_JS,
                ),
                "controls.js" => Response::new(
                    200,
                    "OK",
                    "text/javascript; charset=utf-8",
                    simlib::CONTROLS_JS,
                ),
                "fill.js" => {
                    Response::new(200, "OK", "text/javascript; charset=utf-8", simlib::FILL_JS)
                }
                "base.css" => Response::new(200, "OK", "text/css; charset=utf-8", simlib::BASE_CSS),
                _ => Response::text(404, "Not Found", "not found"),
            }
        }
        ("GET", "/api/workspace.json") => api_workspace(shared),
        // 组件作用域 CSS（#95 / #94 前半步）：server 用 fence 同一入口抽组件样式，
        // 双分支改写后供给——客户端 expand.js 只注入本链接，CSS 语义单真相在 Rust。
        (m, p) if p.starts_with("/yio-preview/comp-style/") && (m == "GET" || m == "HEAD") => {
            serve_comp_style(shared, &p["/yio-preview/comp-style/".len()..])
        }
        ("GET", "/_yio/ping") => Response::json(
            200,
            "OK",
            json!({"ok": true, "token": shared.token, "pid": std::process::id()}),
        ),
        ("POST", "/_yio/shutdown") => match req.header("x-yio-token") {
            Some(t) if t == shared.token => {
                shared.shutdown.store(true, Ordering::SeqCst);
                Response::json(200, "OK", json!({"ok": true}))
            }
            _ => Response::text(403, "Forbidden", "bad token"),
        },
        (m, p) if p.starts_with("/ws/") => {
            if m != "GET" && m != "HEAD" {
                return Response::text(405, "Method Not Allowed", "GET/HEAD only");
            }
            serve_workspace_file(&shared.ui, &p[4..], &shared.fonts_css, req)
        }
        ("GET", "/favicon.ico") | ("HEAD", "/favicon.ico") => {
            Response::new(204, "No Content", "image/x-icon", [])
        }
        _ => Response::text(404, "Not Found", "not found"),
    }
}

/// `/api/workspace.json`：外壳左树 + 模拟脚本（组件展开 recipe）的唯一数据源。
/// 包/页结构用与打包同一套 resolve_html_list（口径不漂移）；组件注册表直接
/// 复用打包期扫描器（名字 → 源文件路径）。
fn api_workspace(shared: &Shared) -> Response {
    let ws = &shared.ws;
    let mut packages = Vec::new();
    for pkg in &ws.packages {
        let pages = pkg.pages(&shared.ui).unwrap_or_default().into_values().map(|p| p.to_string_lossy().replace('\\', "/").trim_start_matches("./").to_owned())
            .map(|rel| {
                let stem = Path::new(&rel)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let page_dir = Path::new(&rel).parent().unwrap_or(Path::new(""));
                json!({
                    "name": stem,
                    "path": rel,
                    "url": format!("/ws/{rel}"),
                    "has_sim": shared.ui.join(page_dir).join("preview/main.js").is_file() || shared.ui.join(page_dir).join(format!("preview/pages/{stem}.js")).is_file() || shared.ui.join(page_dir).join(format!("{stem}.preview.js")).is_file(),
                })
            })
            .collect::<Vec<_>>();
        packages.push(json!({"name": pkg.name, "pages": pages}));
    }
    let components = yio_compiler::expand::scan_component_registry(&shared.ui, &ws.packages)
        .map(|(reg, _)| {
            serde_json::Map::from_iter(
                reg.entries()
                    .map(|(name, def)| (name.clone(), json!(def.html_rel))),
            )
        })
        .unwrap_or_default();
    let design = ws
        .design
        .as_ref()
        .map(|d| json!([d.w, d.h]))
        .unwrap_or(serde_json::Value::Null);
    Response::json(
        200,
        "OK",
        json!({
            "design": design,
            "match_mode": ws.match_mode.clone().unwrap_or_else(|| "letterbox".into()),
            "packages": packages,
            "components": serde_json::Value::Object(components),
        }),
    )
}

/// `/yio-preview/comp-style/<name>.css`：组件样式的浏览器作用域版。fence 同一
/// 入口（`parse_html_to_ir_named`）抽 `<style>` 文本 + `<link rel=stylesheet>`
/// 内容，`preview_comp_style::rewrite_component_css` 双分支改写后供给。注册表
/// 复用打包期扫描器（live 读源——预览哲学：读活文件，不快照打包期解析）。
fn workspace_text(root: &Path, rel: &str) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let path = root.join(normalize_rel(rel)?).canonicalize().ok()?;
    if !path.starts_with(root) {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn serve_comp_style(shared: &Shared, rest: &str) -> Response {
    let Some(name) = rest.strip_suffix(".css") else {
        return Response::text(404, "Not Found", "expected <name>.css");
    };
    // 组件名围栏 [a-z0-9-]（注册表入口已验）：内插进改写器的属性选择器前的最后防线。
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Response::text(404, "Not Found", "bad component name");
    }
    let Ok((reg, _)) =
        yio_compiler::expand::scan_component_registry(&shared.ui, &shared.ws.packages)
    else {
        return Response::text(
            500,
            "Internal Server Error",
            "component registry has errors (see `yio check`)",
        );
    };
    let Some((_, def)) = reg.entries().find(|(n, _)| n.as_str() == name) else {
        return Response::text(404, "Not Found", "unknown component");
    };
    let html_rel = def.html_rel.clone();
    let Some(src) = workspace_text(&shared.ui, &html_rel) else {
        return Response::text(404, "Not Found", "component source unreadable");
    };
    let raw = yio_fence::tree_builder::parse_html_to_ir_named(&src, html_rel.clone());
    let mut css = String::new();
    for sheet in raw.stylesheets {
        let text = match sheet {
            yio_fence::tree_builder::StyleSource::Embedded(span) => {
                crate::preview_comp_style::rewrite_component_css(
                    name,
                    &src[span.start..span.end],
                    &html_rel,
                )
            }
            yio_fence::tree_builder::StyleSource::Linked(href, _) => {
                let base = html_rel.rsplit_once('/').map_or("", |(b, _)| b);
                let Some(rel) = crate::preview_comp_style::resolve_ws_rel(base, &href) else {
                    return Response::text(400, "Bad Request", "invalid component stylesheet");
                };
                let Some(style) = workspace_text(&shared.ui, &rel) else {
                    return Response::text(404, "Not Found", "component stylesheet not found");
                };
                crate::preview_comp_style::rewrite_component_css(name, &style, &rel)
            }
        };
        css.push_str(&text);
        css.push('\n');
    }
    let body = css;
    let body = rewrite_env_to_vars(&body);
    Response::new(200, "OK", "text/css; charset=utf-8", body)
}

/// serve 工作区文件：路径沙箱（canonicalize 后必须仍在工作区内；拒绝点开头
/// 路径段）+ HTML 注入两个 ESM 入口（存在才注入）。
///
/// 缓存口径（#96）：HTML 恒 no-store（注入产物依赖外部脚本存在性，不能按 mtime
/// 复用）；其余静态资产（字体/图/CSS/JS）revalidate——`no-cache`、`Last-Modified`、
/// `If-Modified-Since` 命中即 304。活文件语义不变（每次导航都校验 mtime，改动
/// 即刻 200 新字节），但免重传——工作区 25MB 级字体在 no-store 下每次导航全量
/// 重传，把 @font-face `font-display: block` 的隐形文字窗拉成常态。
fn serve_workspace_file(ui: &Path, rel: &str, fonts_css: &str, req: &Request) -> Response {
    let Some(safe_rel) = normalize_rel(rel) else {
        return Response::text(403, "Forbidden", "path escapes workspace");
    };
    let full = ui.join(&safe_rel);
    let canon_root = match std::fs::canonicalize(ui) {
        Ok(p) => p,
        Err(_) => return Response::text(500, "Internal Server Error", "workspace root unreadable"),
    };
    let canon = match std::fs::canonicalize(&full) {
        Ok(p) => p,
        Err(_) => return Response::text(404, "Not Found", "not found"),
    };
    if !canon.starts_with(&canon_root) {
        return Response::text(403, "Forbidden", "path escapes workspace");
    }
    if !canon.is_file() {
        return Response::text(404, "Not Found", "not found");
    }
    let mime = mime_for(&canon);
    let mtime = std::fs::metadata(&canon)
        .and_then(|m| m.modified())
        .ok()
        .map(http_date);
    // 注入判定按前缀（text/* 已带 charset 后缀，等值比较会漏判）。
    if mime.starts_with("text/html") {
        let mut body = match std::fs::read(&canon) {
            Ok(b) => b,
            Err(_) => return Response::text(500, "Internal Server Error", "read failed"),
        };
        let dir = canon.parent().unwrap_or(Path::new("")).to_path_buf();
        let stem = canon
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let html = String::from_utf8_lossy(&body).into_owned();
        let html = rewrite_part_pseudo_in_html(&html);
        body = inject_preview_scripts(&html, &dir, &stem, fonts_css).into_bytes();
        return Response::new(200, "OK", mime, body);
    }
    // revalidate：浏览器回传的 If-Modified-Since 与我们发出的 Last-Modified 同源
    // （浏览器原样回显），字符串等值即命中——省去 HTTP-date 解析。
    if let (Some(lm), Some(ims)) = (&mtime, req.header("if-modified-since"))
        && lm == ims
    {
        let mut resp = Response::new(304, "Not Modified", mime, []);
        resp.last_modified = Some(lm.clone());
        return resp;
    }
    let mut resp = match std::fs::read(&canon) {
        Ok(b) => {
            // 外链 CSS 同 HTML 待遇：env() 改写保真（见 rewrite_env_to_vars）
            let body = if mime.starts_with("text/css") {
                rewrite_env_to_vars(&crate::components::rewrite_part_pseudo(
                    &String::from_utf8_lossy(&b),
                ))
                .into_bytes()
            } else {
                b
            };
            Response::new(200, "OK", mime, body)
        }
        Err(_) => return Response::text(500, "Internal Server Error", "read failed"),
    };
    resp.last_modified = mtime;
    resp
}

/// SystemTime → RFC 7231 HTTP-date（`Sun, 06 Nov 1994 08:49:37 GMT`）。仅服务端
/// 自产自销（Last-Modified 产出 + 与浏览器回显串等值比较），不解析外来日期。
fn http_date(t: std::time::SystemTime) -> String {
    let secs = t
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
    // civil_from_days（Howard Hinnant）：天数 → (y, m, d)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    const WEEKDAY: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]; // 1970-01-01 = 周四
    const MONTH: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        WEEKDAY[days.rem_euclid(7) as usize],
        d,
        MONTH[(mo - 1) as usize],
        y,
        h,
        m,
        s
    )
}

/// 相对路径规整：URL 解码后逐段校验——拒绝 `..`/反斜杠/点开头段（`.yio`、
/// `.git` 不可达）。返回以正斜杠重组的工作区相对路径。
fn normalize_rel(rel: &str) -> Option<String> {
    let mut parts = Vec::new();
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains('\\') || seg.starts_with('.') {
            return None;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            // to_digit(16) 对非十六进制字符天然返回 None。
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mime_for(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        // 文本类一律带 charset=utf-8（#92）：浏览器对无 charset 的 text/* 按本地
        // 传统编码解码，静态中文会乱码；ESM 因规范恒 UTF-8 不受影响——恰好证明
        // 同一 server 两套解码真相的不一致。application/json 例外：RFC 8259 JSON
        // 恒 UTF-8 且未定义 charset 参数，fetch/XHR 的 .json() 不看它，带上无效果。
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "md" => "text/plain; charset=utf-8",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// 按工作区 fonts 段生成注入页面的字体样式（#104）。每字体一条 `@font-face`，
/// URL 用 `/ws/` 绝对路径——fonts[].file 是工作区根相对路径，任意页面目录深度
/// 下都解析到同一文件。`default=true` 的 family 追加一条 `body` 规则：core 里
/// default 的语义是「未声明 font-family 的文本兜底」，浏览器 UA 默认是系统
/// serif，不镜像则在「无 font-family 文本」上预览与运行时分叉。
///
/// 浏览器吃不了的格式跳过并告警（stderr 进度通道）：`.ttc` 无浏览器支持；
/// file 缺失（json 与磁盘脱节）同样跳过 + 告警——静默回落系统字体正是 #104
/// 报的「排版失真且无提示」。
fn build_fonts_css(ui: &Path, fonts: &[yio_project::Font]) -> String {
    let mut css = String::new();
    let mut families = Vec::new();
    for f in fonts {
        let full = ui.join(&f.file);
        if !full.is_file() {
            eprintln!(
                "preview: font '{}' file missing: {} (skipped)",
                f.family, f.file
            );
            continue;
        }
        let ext = full
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        let fmt = match ext.as_deref() {
            Some("ttf") => "truetype",
            Some("otf") => "opentype",
            Some("woff") => "woff",
            Some("woff2") => "woff2",
            Some("ttc") => {
                eprintln!(
                    "preview: font '{}' is .ttc — browsers cannot load TrueType Collections (skipped)",
                    f.family
                );
                continue;
            }
            _ => {
                eprintln!(
                    "preview: font '{}' has non-web extension: {} (skipped)",
                    f.family, f.file
                );
                continue;
            }
        };
        let url = format!("/ws/{}", f.file.replace(' ', "%20"));
        let fam = f.family.replace('\\', "\\\\").replace('\'', "\\'");
        css.push_str(&format!(
            "@font-face {{ font-family: '{fam}'; src: url({url}) format('{fmt}'); font-display: block; }}\n"
        ));
        if f.default {
            families.insert(0, format!("'{fam}'"));
        } else if f.fallback {
            families.push(format!("'{fam}'"));
        }
    }
    if !families.is_empty() {
        css.push_str(&format!(
            "body {{ font-family: {}, sans-serif; }}\n",
            families.join(",")
        ));
    }
    css
}

/// HTML 注入（#92 分层后的注入约定）：A 层 boot（`/yio-preview/lib/boot.js`，
/// 组件展开 + 控件语义 + base polyfill）**恒注入**；工作区 B 层
/// `<包目录>/preview/main.js`（全页）与 `preview/pages/<页stem>.js`（按页）
/// 存在才追加。module 自带 defer 语义、按注入序执行——boot 先跑（A 层就绪后
/// B 层才动 DOM）。src 用绝对路径（boot 落 server 根路由）；工作区脚本仍用相对
/// 路径（浏览器按页面 URL 解析 → 落回本 server 的 /ws/ 下同一目录）。
/// 字体样式（#104）先插到 `<head>` 开标签后——在页面自身 `<style>`/`<link>`
/// 之前，页面 CSS 想覆盖默认 family 仍能赢（工作区手写是真相源）。
/// env(safe-area-inset-*) → var(--yio-safe-*, 0px) 纯文本改写（#110 预览保真）。
/// 浏览器 env() 原生但恒 0（无 viewport-fit=cover + 无 notch）；不改写则用 env() 的
/// 页面预览/运行时分叉。外壳按当前设备预设把换算后的 design px 写进 iframe 根的
/// CSS 变量（与 safe 参考线同一张预设表 = 同源）。只应施于 CSS 文本。
pub(crate) fn rewrite_env_to_vars(css: &str) -> String {
    css.replace("env(safe-area-inset-top)", "var(--yio-safe-top, 0px)")
        .replace("env(safe-area-inset-right)", "var(--yio-safe-right, 0px)")
        .replace("env(safe-area-inset-bottom)", "var(--yio-safe-bottom, 0px)")
        .replace("env(safe-area-inset-left)", "var(--yio-safe-left, 0px)")
}

/// HTML 内的 CSS 片段改写：`<style>` 块内容 + tag 的 `style="..."` 属性值。
/// 文本节点里的字面 env(...)（如展示 CSS 源码的页面）不动——只动 CSS 上下文。
/// 朴素假设（与既有 insert_fonts_style 同口径）：合法 HTML 属性值里的 '>' 须转义。
fn rewrite_env_in_html(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while i < html.len() {
        // <style ...> 块：内容按 CSS 改写
        if lower[i..].starts_with("<style")
            && let (Some(open_end), Some(close_at)) = (
                lower[i..].find('>').map(|g| i + g + 1),
                lower[i..].find("</style").map(|c| i + c),
            )
            && open_end <= close_at
        {
            out.push_str(&html[i..open_end]);
            out.push_str(&rewrite_env_to_vars(&html[open_end..close_at]));
            i = close_at; // 继续扫 </style> 之后的段落
            continue;
        }
        // 普通段：直通到下一个 '<'
        match html[i..].find('<') {
            None => {
                out.push_str(&html[i..]);
                return out;
            }
            Some(off) if off > 0 => {
                out.push_str(&html[i..i + off]);
                i += off;
                continue;
            }
            _ => {}
        }
        // 此刻 html[i] == '<'
        // 普通 tag：整段（到 '>' 含）内改写 style 属性
        match lower[i..].find('>') {
            None => {
                out.push_str(&html[i..]);
                return out;
            }
            Some(gt) => {
                let seg_end = i + gt + 1; // 含 '>'
                out.push_str(&rewrite_env_in_tag(&html[i..seg_end]));
                i = seg_end;
            }
        }
    }
    out
}

/// 单个 tag 段（`<div ...>`）内的 style 属性改写。
fn rewrite_env_in_tag(tag: &str) -> String {
    let lower = tag.to_ascii_lowercase();
    let Some(mut at) = lower.find("style=") else {
        return tag.to_string();
    };
    let mut out = String::with_capacity(tag.len());
    let mut consumed = 0;
    loop {
        let val_start = at + 7; // 越过 style= 与引号
        let Some(q) = tag[..val_start].chars().last() else {
            break;
        };
        if q != '"' && q != '\'' {
            break; // 无引号属性值（非规范 HTML）：不冒险改写
        }
        let Some(rel) = tag[val_start..].find(q) else {
            break;
        };
        let val_end = val_start + rel;
        out.push_str(&tag[consumed..val_start]);
        out.push_str(&rewrite_env_to_vars(&tag[val_start..val_end]));
        consumed = val_end;
        match lower[consumed..].find("style=") {
            Some(next) => at = consumed + next,
            None => break,
        }
    }
    out.push_str(&tag[consumed..]);
    out
}

/// ::part 平铺重写（#57 preview 保真）：浏览器预览是平铺 DOM（无 shadow 语义），
/// `::part(name)` 原生匹配不到任何元素 → 运行时有样式、预览缺样式的分叉。重写为
/// 平铺等价物：`X::part(name)` → `X [part="name"]`（compound 前缀留作 host 元素，
/// 目标成为其后代——与运行时「host 展开子树内带 part 属性」同构；嵌套组件过宽
/// 匹配的分歧预览本就宽松（组件 CSS 全局命中），可接受）。逐字符扫描捕获 name，
/// 零依赖（本 crate 无 regex）。CSS 外出现 `::part(` 的字符序列不是合法选择器语境，
/// 整串重写无副作用。
fn rewrite_part_pseudo_in_html(html: &str) -> String {
    crate::components::rewrite_part_pseudo(html)
}

pub fn inject_preview_scripts(html: &str, page_dir: &Path, stem: &str, fonts_css: &str) -> String {
    let html = &rewrite_env_in_html(html);
    let html = insert_fonts_style(html, fonts_css);
    let mut tags = String::from(
        r#"<script type="module">import {ready} from "/yio-preview/lib/boot.js"; await ready;"#,
    );
    for rel in [
        "preview/main.js".to_owned(),
        format!("preview/pages/{stem}.js"),
        format!("{stem}.preview.js"),
    ] {
        if page_dir.join(&rel).is_file() {
            tags.push_str(&format!(
                "await import({});",
                serde_json::to_string(&format!("./{rel}")).unwrap()
            ));
        }
    }
    tags.push_str("</script>");
    if let Some(pos) = html.to_ascii_lowercase().rfind("</head>") {
        let mut out = String::with_capacity(html.len() + tags.len());
        out.push_str(&html[..pos]);
        out.push_str(&tags);
        out.push_str(&html[pos..]);
        out
    } else {
        format!("{tags}{html}")
    }
}

/// 字体样式插到 `<head>` 开标签之后。注意 `<head` 前缀也匹配 `<header>`——
/// 须校验后一个字符是 tag 终结（`>` 或空白）。无 head 的退化 HTML 直接前置
///（CSS 位置无关紧要，只有优先级受文档序影响）。
fn insert_fonts_style(html: &str, fonts_css: &str) -> String {
    if fonts_css.is_empty() {
        return html.to_string();
    }
    let style = format!("<style id=\"yio-preview-fonts\">\n{fonts_css}</style>");
    let lower = html.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find("<head") {
        let at = search_from + pos;
        match lower[at + 5..].chars().next() {
            Some('>') | Some(' ') | Some('\t') | Some('\r') | Some('\n') => {
                // 开标签内首个 '>' 是其终点（属性值里出现 '>' 在合法 HTML 里
                // 须转义，不做引号感知）。
                if let Some(gt) = lower[at..].find('>') {
                    let insert_at = at + gt + 1;
                    let mut out = String::with_capacity(html.len() + style.len());
                    out.push_str(&html[..insert_at]);
                    out.push_str(&style);
                    out.push_str(&html[insert_at..]);
                    return out;
                }
            }
            _ => {} // <header> 等：继续找下一个 <head 前缀
        }
        search_from = at + 5;
    }
    format!("{style}{html}")
}

// ---------------------------------------------------------------------------
// 迷你 HTTP 客户端（ping / shutdown 复用检查与 --stop）
// ---------------------------------------------------------------------------

fn http_call(port: u16, method: &str, path: &str, token: Option<&str>) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut req =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    if let Some(t) = token {
        req.push_str(&format!("X-Yio-Token: {t}\r\n"));
    }
    req.push_str("Content-Length: 0\r\n\r\n");
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).ok()?;
    String::from_utf8_lossy(&buf)
        .split("\r\n\r\n")
        .nth(1)
        .map(|b| b.to_string())
}

/// ping 通则返回 server 的 JSON body（含 token）。
fn ping(info: &ServerInfo) -> Option<serde_json::Value> {
    let body = http_call(info.port, "GET", "/_yio/ping", None)?;
    serde_json::from_str(&body).ok()
}

fn request_shutdown(info: &ServerInfo) {
    let _ = http_call(info.port, "POST", "/_yio/shutdown", Some(&info.token));
}

/// 内嵌外壳资产（templates/preview-shell/，手写无构建）。
mod shell {
    pub const INDEX: &str = include_str!("../templates/preview-shell/index.html");
    pub const APP_JS: &str = include_str!("../templates/preview-shell/app.js");
    pub const STYLE_CSS: &str = include_str!("../templates/preview-shell/style.css");
}

/// 预览 A 层库（templates/preview/lib/，#92）：boot 引导 / 组件展开 / 控件语义 /
/// 演示填充 / 结构性 polyfill——「单真相语义」的框架真相副本，经路由
/// `/yio-preview/lib/*` 供给（与运行二进制天然同版本），工作区不拷贝。
mod simlib {
    pub const BOOT_JS: &str = concat!(
        include_str!("../templates/nine-slice.js"),
        "\n",
        include_str!("../templates/preview/lib/boot.js")
    );
    pub const EXPAND_JS: &str = concat!(
        include_str!("../templates/preview/lib/expand-loader.js"),
        "\n",
        include_str!("../templates/components.js")
    );
    pub const CONTROLS_JS: &str = concat!(
        include_str!("../templates/progress.js"),
        "\n",
        include_str!("../templates/preview/lib/controls.js"),
        "\nexport { wireControls, wireTabs, wireTrees, wireDialogs, wireProgressbars, wireSliders, wireSwitchesAndRadios, wireComboboxes, wireSpinbuttons, wireTextboxes };"
    );
    pub const FILL_JS: &str = include_str!("../templates/preview/lib/fill.js");
    pub const BASE_CSS: &str = include_str!("../templates/fence-preview.css");
}
