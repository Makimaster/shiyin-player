use std::collections::BTreeMap;

use md5::{Digest, Md5};

use crate::error::AppError;

const MIXIN_KEY_ENC_TAB: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

pub fn sign(
    params: BTreeMap<&str, String>,
    img_key: &str,
    sub_key: &str,
    wts: i64,
) -> Result<String, AppError> {
    if [img_key, sub_key]
        .iter()
        .any(|key| key.len() != 32 || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err(AppError::Internal("B站 WBI 密钥格式异常".into()));
    }
    let keys = format!("{img_key}{sub_key}");
    let mixin: String = MIXIN_KEY_ENC_TAB[..32]
        .iter()
        .map(|&index| char::from(keys.as_bytes()[index]))
        .collect();
    let mut params = params;
    params.insert("wts", wts.to_string());
    params.remove("w_rid");
    let query = params
        .into_iter()
        .map(|(key, value)| {
            let value: String = value.chars().filter(|c| !"!'()*".contains(*c)).collect();
            format!("{}={}", encode(key), encode(&value))
        })
        .collect::<Vec<_>>()
        .join("&");
    let digest = Md5::digest(format!("{query}{mixin}"));
    Ok(format!("{query}&w_rid={digest:x}"))
}

fn encode(value: &str) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            result.push(char::from(byte));
        } else {
            let _ = write!(result, "%{byte:02X}");
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_sorted_rfc3986_query_with_punctuation_removed() {
        let query = sign(
            BTreeMap::from([("keyword", "中文 空格!'()*".into()), ("page", "2".into())]),
            "7cd084941338484aae1ad9425b84077c",
            "4932caff0ff746eab6f01bf08b70ac45",
            1700000000,
        )
        .unwrap();
        let plain = "keyword=%E4%B8%AD%E6%96%87%20%E7%A9%BA%E6%A0%BC&page=2&wts=1700000000";
        assert_eq!(
            query,
            format!(
                "{plain}&w_rid={:x}",
                Md5::digest(format!("{plain}ea1db124af3c7062474693fa704f4ff8"))
            )
        );
    }
}
