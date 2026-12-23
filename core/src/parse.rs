use url::Url;

use crate::address;
use crate::amount;
use crate::constants;
use crate::currency::Currency;
use crate::error::ParseError;
use crate::link::ParsedLink;

/// HashPort Wallet決済リンクをパースし、構成要素に分解する。
///
/// パイプラインの順序: URLパース → ホスト検証 → URL形状の検証（スキーム・
/// ユーザー情報・ポート・パス） → クエリ抽出 → 通貨・チェーン判定 →
/// アドレス検証（ゼロアドレス・トークンコントラクト自身の拒否を含む） →
/// 金額デコード → 構築。各ステップでエラーがあればその時点で返す。
pub fn parse(input: &str) -> Result<ParsedLink, ParseError> {
    let url = Url::parse(input).map_err(|e| ParseError::InvalidUrl {
        message: e.to_string(),
    })?;

    // `url::Url` はWHATWG URL仕様に従いホストを小文字化するため、この
    // 比較は特別なコードなしに大文字小文字を区別しない。
    // "link.expo2025-wallet.com.evil.example" のようなサブドメイン
    // なりすましを拒否するため、サフィックス一致ではなく完全一致とする。
    let host = url.host_str().ok_or_else(|| ParseError::UnsupportedHost {
        host: String::new(),
    })?;
    if host != constants::EXPECTED_HOST {
        return Err(ParseError::UnsupportedHost {
            host: host.to_string(),
        });
    }
    check_url_shape(&url)?;

    let mut to_raw = None;
    let mut currency_raw = None;
    let mut amount_raw = None;
    let mut to_name = None;
    let mut link_type = None;
    // 同名のクエリパラメータが重複する場合（例: `to=X&to=Y`）は後勝ちと
    // なる。URL全体がユーザーに見えるものであり、エラーにするほどの
    // 攻撃面ではないため、意図的にこの挙動のままとしている。
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "to" => to_raw = Some(v.into_owned()),
            "master_currency_id" => currency_raw = Some(v.into_owned()),
            "amount" => amount_raw = Some(v.into_owned()),
            "to_name" => to_name = Some(v.into_owned()),
            "type" => link_type = Some(v.into_owned()),
            _ => {}
        }
    }

    let to_raw = to_raw.ok_or(ParseError::MissingParam { name: "to" })?;
    let currency_raw = currency_raw.ok_or(ParseError::MissingParam {
        name: "master_currency_id",
    })?;

    // `master_currency_id` は通貨だけでなくチェーンも同時に決定する。
    let (currency, chain_id) = Currency::from_raw_id(&currency_raw)?;
    let to = address::parse_address(&to_raw)?;
    // ゼロアドレスやトークンコントラクト自身への送金は資金を失うだけなので、
    // 寛容な順方向でも拒否する。
    address::check_recipient(to)?;
    // `amount` は元URLに存在しないことがあるため必須パラメータとしない。
    // 存在する場合のみ16進デコードする。
    let amount = amount_raw
        .map(|raw| amount::parse_amount_hex(&raw))
        .transpose()?;

    Ok(ParsedLink {
        to,
        currency,
        chain_id,
        amount,
        to_name,
        link_type,
    })
}

/// ホスト以外の部分が、HashPort Walletが実際に生成するリンクの形
/// （`https://<host>/pay?...`）と一致するかを検査する。
///
/// これはセキュリティ上重要である。ホストだけを見ると
/// `javascript://link.expo2025-wallet.com/%0a<任意のJS>` のようなURLも通り、
/// `is_supported` の結果を信じてリンク先に使う利用側でXSSになるため、
/// スキームは必ず検査する。ユーザー情報（`https://evil.example@<host>/`）・
/// ポート・別のパスも、正規のリンクには現れず、見た目や遷移先を偽る余地に
/// しかならないため拒否する。
///
/// `url::Url` は既定ポートの明示（`:443`）を取り除くため、それは受理される。
fn check_url_shape(url: &Url) -> Result<(), ParseError> {
    let message = if url.scheme() != constants::HASHPORT_LINK_SCHEME {
        "scheme must be https"
    } else if !url.username().is_empty() || url.password().is_some() {
        "userinfo is not allowed"
    } else if url.port().is_some() {
        "port is not allowed"
    } else if url.path() != constants::HASHPORT_LINK_PATH {
        "path must be /pay"
    } else {
        return Ok(());
    };
    Err(ParseError::InvalidUrl {
        message: message.to_string(),
    })
}
