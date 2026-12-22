//! 可选基础设施：S3 兼容对象存储（媒体）+ Redis（页面缓存）。
//! 均通过环境变量启用，未配置时回退本地磁盘 / 内存缓存。
//! S3 用自研 SigV4 签名；Redis 用自研 RESP 客户端，零新依赖。

use ring::hmac;

/* ---- S3 ---- */

pub struct S3Config {
    pub endpoint: String, // 如 https://s3.amazonaws.com 或 https://<account>.r2.cloudflarestorage.com
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub prefix: String,
    pub public_url: String, // CDN/公开域名，可空
}

pub fn s3_config() -> Option<S3Config> {
    let bucket = std::env::var("CMS_S3_BUCKET").ok()?;
    let access_key = std::env::var("CMS_S3_ACCESS_KEY").ok()?;
    let secret_key = std::env::var("CMS_S3_SECRET_KEY").ok()?;
    Some(S3Config {
        endpoint: std::env::var("CMS_S3_ENDPOINT")
            .unwrap_or_else(|_| "https://s3.amazonaws.com".to_string())
            .trim_end_matches('/').to_string(),
        bucket,
        region: std::env::var("CMS_S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
        access_key,
        secret_key,
        prefix: std::env::var("CMS_S3_PREFIX").unwrap_or_else(|_| "media".to_string()),
        public_url: std::env::var("CMS_S3_PUBLIC_URL").unwrap_or_default()
            .trim_end_matches('/').to_string(),
    })
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let k = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&k, data).as_ref().to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// epoch 秒 -> (YYYYMMDD, YYYYMMDDTHHMMSSZ) UTC
fn amz_dates(epoch: i64) -> (String, String) {
    let days = epoch.div_euclid(86400);
    let secs = epoch.rem_euclid(86400);
    // civil from days (Howard Hinnant 算法)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let date = format!("{y:04}{m:02}{d:02}");
    let time = format!("{:02}{:02}{:02}", secs / 3600, (secs % 3600) / 60, secs % 60);
    (date.clone(), format!("{date}T{time}Z"))
}

/// 上传到 S3，返回公开 URL
pub async fn s3_put(cfg: &S3Config, key: &str, bytes: Vec<u8>,
                    content_type: &str) -> Result<String, String> {
    let host = cfg.endpoint.split("://").nth(1).unwrap_or(&cfg.endpoint)
        .split('/').next().unwrap_or("").to_string();
    let path = format!("/{}/{}", cfg.bucket, key);
    let payload_hash = crate::full::sha256_hex_bytes(&bytes);
    let (date, amz_date) = amz_dates(crate::full::now());
    let canonical_headers = format!(
        "content-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
    let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "PUT\n{path}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}");
    let scope = format!("{date}/{}/s3/aws4_request", cfg.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        crate::full::sha256_hex(&canonical_request));
    let k_date = hmac_sha256(format!("AWS4{}", cfg.secret_key).as_bytes(), date.as_bytes());
    let k_region = hmac_sha256(&k_date, cfg.region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        cfg.access_key);
    let url = format!("{}{path}", cfg.endpoint);
    let resp = reqwest::Client::new().put(&url)
        .header("content-type", content_type)
        .header("x-amz-content-sha256", &payload_hash)
        .header("x-amz-date", &amz_date)
        .header("authorization", authorization)
        .body(bytes)
        .send().await.map_err(|e| format!("S3 上传失败：{e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("S3 上传 HTTP {status}：{}", &text[..text.len().min(300)]));
    }
    if cfg.public_url.is_empty() {
        Ok(url)
    } else {
        Ok(format!("{}/{key}", cfg.public_url))
    }
}

/* ---- Redis（RESP，同步短连接，供页面缓存用） ---- */

pub fn redis_addr() -> Option<(String, u16, Option<String>)> {
    // CMS_REDIS_URL=redis://[:password@]host[:port][/db]
    let url = std::env::var("CMS_REDIS_URL").ok()?;
    let rest = url.strip_prefix("redis://")?;
    let (auth, hostport) = match rest.rsplit_once('@') {
        Some((a, h)) => (Some(a.trim_start_matches(':').to_string()), h),
        None => (None, rest),
    };
    let hostport = hostport.split('/').next().unwrap_or(hostport);
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().unwrap_or(6379)),
        None => (hostport.to_string(), 6379),
    };
    Some((host, port, auth.filter(|a| !a.is_empty())))
}

fn resp_command(args: &[&str]) -> Vec<u8> {
    let mut out = format!("*{}\r\n", args.len()).into_bytes();
    for a in args {
        out.extend_from_slice(format!("${}\r\n", a.len()).as_bytes());
        out.extend_from_slice(a.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

fn resp_read(stream: &mut std::net::TcpStream) -> Option<String> {
    use std::io::Read;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        // 简单判定：简单字符串/错误以 \r\n 结尾；批量字符串按长度
        if let Some(text) = parse_resp(&buf) {
            return text;
        }
        match stream.read(&mut tmp) {
            Ok(0) => return parse_resp(&buf).flatten(),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => return None,
        }
        if buf.len() > 8 * 1024 * 1024 {
            return None;
        }
    }
}

/// 返回 Some(Option<String>) 表示已解析完整（内层 None = nil）
fn parse_resp(buf: &[u8]) -> Option<Option<String>> {
    if buf.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(buf);
    match buf[0] {
        b'+' | b'-' | b':' => {
            let end = text.find("\r\n")?;
            Some(Some(text[1..end].to_string()))
        }
        b'$' => {
            let header_end = text.find("\r\n")?;
            let len: i64 = text[1..header_end].parse().ok()?;
            if len < 0 {
                return Some(None);
            }
            let start = header_end + 2;
            if buf.len() < start + len as usize + 2 {
                return None;
            }
            Some(Some(String::from_utf8_lossy(&buf[start..start + len as usize]).to_string()))
        }
        _ => Some(None),
    }
}

fn redis_conn() -> Option<std::net::TcpStream> {
    use std::io::Write;
    let (host, port, auth) = redis_addr()?;
    let addr = format!("{host}:{port}").parse().ok()
        .or_else(|| std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port))
            .ok()?.next())?;
    let mut stream = std::net::TcpStream::connect_timeout(
        &addr, std::time::Duration::from_millis(300)).ok()?;
    stream.set_read_timeout(Some(std::time::Duration::from_millis(500))).ok()?;
    stream.set_write_timeout(Some(std::time::Duration::from_millis(500))).ok()?;
    if let Some(pass) = auth {
        stream.write_all(&resp_command(&["AUTH", &pass])).ok()?;
        resp_read(&mut stream)?;
    }
    Some(stream)
}

pub fn redis_get(key: &str) -> Option<String> {
    use std::io::Write;
    let mut stream = redis_conn()?;
    stream.write_all(&resp_command(&["GET", key])).ok()?;
    resp_read(&mut stream)
}

pub fn redis_setex(key: &str, ttl_secs: u64, value: &str) {
    use std::io::Write;
    if let Some(mut stream) = redis_conn() {
        let _ = stream.write_all(&resp_command(
            &["SET", key, value, "EX", &ttl_secs.to_string()]));
        let _ = resp_read(&mut stream);
    }
}

pub fn redis_ping() -> bool {
    use std::io::Write;
    match redis_conn() {
        Some(mut stream) => {
            stream.write_all(&resp_command(&["PING"])).is_ok()
                && resp_read(&mut stream).map(|r| r == "PONG").unwrap_or(false)
        }
        None => false,
    }
}
