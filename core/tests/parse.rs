use alloy_primitives::U256;
use hpw_convert_eip681::{is_supported, parse, validate_checksum, ChainId, Currency, ParseError};

const CHECKSUM_ADDR: &str = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
const JPYC_ADDR: &str = "0xE7C3D8C9a439feDe00D2600032D5dB0Be71C3c29";
const ONE_TOKEN_HEX: &str = "de0b6b3a7640000";
const ONE_TOKEN_DECIMAL: &str = "1000000000000000000";

fn url(query: &str) -> String {
    format!("https://link.expo2025-wallet.com/pay?{query}")
}

#[test]
fn happy_path_with_0x_prefixed_amount_and_to_name() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}&to_name=Test%20Shop"
    ));
    let parsed = parse(&link).expect("should parse");

    assert_eq!(parsed.to.to_string(), CHECKSUM_ADDR);
    assert_eq!(
        parsed.amount,
        Some(U256::from_str_radix(ONE_TOKEN_HEX, 16).unwrap())
    );
    assert_eq!(parsed.to_name.as_deref(), Some("Test Shop"));
    assert_eq!(
        parsed.to_eip681(),
        format!(
            "ethereum:{JPYC_ADDR}@137/transfer?address={CHECKSUM_ADDR}&uint256={ONE_TOKEN_DECIMAL}"
        )
    );
    assert!(is_supported(&link));
}

#[test]
fn amount_param_absent_is_none_and_omitted_from_eip681() {
    // 元URLに `amount` パラメータ自体が存在しないケース。エラーにはせず、
    // `amount` を `None` として扱い、EIP-681出力からも `uint256=` を省く。
    let link = url(&format!("to={CHECKSUM_ADDR}&master_currency_id=487"));
    let parsed = parse(&link).expect("should parse");

    assert_eq!(parsed.amount, None);
    assert_eq!(
        parsed.to_eip681(),
        format!("ethereum:{JPYC_ADDR}@137/transfer?address={CHECKSUM_ADDR}")
    );
    assert!(is_supported(&link));
}

#[test]
fn amount_without_0x_prefix_matches_prefixed_form() {
    let with_prefix = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    ));
    let without_prefix = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount={ONE_TOKEN_HEX}"
    ));

    let a = parse(&with_prefix).expect("should parse");
    let b = parse(&without_prefix).expect("should parse");
    assert_eq!(a.amount, b.amount);
}

#[test]
fn all_digit_amount_is_decoded_as_hex_not_decimal() {
    // 回帰テスト: プレフィックスなしで数字のみからなる値に対して素朴に
    // `U256::from_str` を使うと10進としてパースされてしまう。"1000" は
    // 10進1000ではなく16進0x1000（4096）としてデコードされなければならない。
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=1000"
    ));
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.amount, Some(U256::from(4096u32)));
}

#[test]
fn to_name_absent_is_none() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    ));
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.to_name, None);
}

#[test]
fn to_name_present_but_empty_is_some_empty_string() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}&to_name="
    ));
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.to_name, Some(String::new()));
}

#[test]
fn unknown_query_param_is_ignored() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}&foo=bar"
    ));
    assert!(parse(&link).is_ok());
}

#[test]
fn type_dynamic_param_is_captured_as_link_type() {
    // HashPort Wallet側の仕様変更で、URL末尾に `type=dynamic` が付与される
    // ようになった。`to_name` と同様に、解釈を加えず生の値をそのまま
    // `link_type` に保持する（取りうる値の全体像が未確認のため、bool等に
    // 決め打ちしない）。
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}&to_name=Cafe&type=dynamic"
    ));
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.to.to_string(), CHECKSUM_ADDR);
    assert_eq!(
        parsed.amount,
        Some(U256::from_str_radix(ONE_TOKEN_HEX, 16).unwrap())
    );
    assert_eq!(parsed.link_type.as_deref(), Some("dynamic"));
}

// HashPort Walletが実際に生成した100 JPYCの決済リンク（チェーン違い）。
// `amount` は64桁にゼロ埋めされた16進で、0x56bc75e2d63100000 = 100 * 10^18。
const REAL_LINK_TO: &str = "0x9aD4Ba3D9FB338Cd9C836cD5f222BB5fF8ab2456";
const REAL_LINK_AMOUNT_HEX: &str =
    "0x0000000000000000000000000000000000000000000000056bc75e2d63100000";
const HUNDRED_TOKENS_DECIMAL: &str = "100000000000000000000";

fn real_link(master_currency_id: &str) -> String {
    url(&format!(
        "to={REAL_LINK_TO}&master_currency_id={master_currency_id}&amount={REAL_LINK_AMOUNT_HEX}&to_name=oa&type=dynamic"
    ))
}

fn assert_real_link_resolves_to_chain(master_currency_id: &str, expected_chain: ChainId) {
    let link = real_link(master_currency_id);
    let parsed = parse(&link).expect("should parse");

    assert_eq!(parsed.currency, Currency::Jpyc);
    assert_eq!(parsed.chain_id, expected_chain);
    assert_eq!(parsed.to.to_string(), REAL_LINK_TO);
    assert_eq!(
        parsed.amount,
        Some(U256::from(100u8) * U256::from(10u8).pow(U256::from(18u8)))
    );
    assert_eq!(parsed.to_name.as_deref(), Some("oa"));
    assert_eq!(parsed.link_type.as_deref(), Some("dynamic"));
    // JPYCは全対応チェーンで同一コントラクトアドレスのため、EIP-681出力で
    // 変わるのは `@<chain_id>` の部分のみ。
    assert_eq!(
        parsed.to_eip681(),
        format!(
            "ethereum:{JPYC_ADDR}@{}/transfer?address={REAL_LINK_TO}&uint256={HUNDRED_TOKENS_DECIMAL}",
            expected_chain.0
        )
    );
    assert!(is_supported(&link));
}

#[test]
fn polygon_jpyc_link_resolves_to_chain_137() {
    assert_real_link_resolves_to_chain("487", ChainId::POLYGON);
    assert_eq!(ChainId::POLYGON.0, 137);
}

#[test]
fn avalanche_jpyc_link_resolves_to_chain_43114() {
    assert_real_link_resolves_to_chain("489", ChainId::AVALANCHE);
    assert_eq!(ChainId::AVALANCHE.0, 43114);
}

#[test]
fn ethereum_jpyc_link_resolves_to_chain_1() {
    assert_real_link_resolves_to_chain("490", ChainId::ETHEREUM);
    assert_eq!(ChainId::ETHEREUM.0, 1);
}

#[test]
fn kaia_jpyc_link_resolves_to_chain_8217() {
    assert_real_link_resolves_to_chain("712", ChainId::KAIA);
    assert_eq!(ChainId::KAIA.0, 8217);
}

#[test]
fn currency_id_adjacent_to_supported_ones_is_rejected() {
    // 対応ID（487/489/490）に挟まれた488は未確認のIDであり、推測で
    // 受理してはならない。
    let link = real_link("488");
    assert_eq!(
        parse(&link),
        Err(ParseError::UnsupportedCurrency {
            id: "488".to_string()
        })
    );
}

#[test]
fn link_type_absent_is_none() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    ));
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.link_type, None);
}

#[test]
fn uppercase_host_is_accepted_case_insensitively() {
    let link = format!(
        "https://LINK.EXPO2025-WALLET.COM/pay?to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    );
    assert!(parse(&link).is_ok());
}

#[test]
fn wrong_host_is_rejected() {
    let link = format!(
        "https://evil.example.com/pay?to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    );
    assert_eq!(
        parse(&link),
        Err(ParseError::UnsupportedHost {
            host: "evil.example.com".to_string()
        })
    );
    assert!(!is_supported(&link));
}

#[test]
fn suffix_spoofed_host_is_rejected_not_suffix_matched() {
    let link = format!(
        "https://link.expo2025-wallet.com.evil.com/pay?to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    );
    assert!(matches!(
        parse(&link),
        Err(ParseError::UnsupportedHost { .. })
    ));
}

/// ホストは正しいが、それ以外の形が正規のリンクと異なるURLが拒否されること。
fn assert_invalid_url(prefix: &str, expected_message: &str) {
    let link = format!("{prefix}?to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x1");
    assert_eq!(
        parse(&link),
        Err(ParseError::InvalidUrl {
            message: expected_message.to_string()
        }),
        "{link:?}"
    );
    assert!(!is_supported(&link), "{link:?}");
}

#[test]
fn non_https_scheme_is_rejected() {
    // `javascript:` を通すと、`is_supported` を信じてリンク先に使う利用側で
    // XSSになる。タブや大文字でスキームを崩した表記はURLパーサーが正規化する。
    for prefix in [
        "javascript://link.expo2025-wallet.com/%0aalert(1)//",
        "JavaScript://link.expo2025-wallet.com/pay",
        " java\tscript://link.expo2025-wallet.com/pay",
        "data://link.expo2025-wallet.com/pay",
        "http://link.expo2025-wallet.com/pay",
        "ftp://link.expo2025-wallet.com/pay",
        "intent://link.expo2025-wallet.com/pay",
    ] {
        assert_invalid_url(prefix, "scheme must be https");
    }
}

#[test]
fn userinfo_is_rejected() {
    for prefix in [
        "https://evil.example@link.expo2025-wallet.com/pay",
        "https://user:pw@link.expo2025-wallet.com/pay",
        "https://:pw@link.expo2025-wallet.com/pay",
    ] {
        assert_invalid_url(prefix, "userinfo is not allowed");
    }
}

#[test]
fn non_default_port_is_rejected() {
    assert_invalid_url(
        "https://link.expo2025-wallet.com:8443/pay",
        "port is not allowed",
    );
    // 既定ポートの明示はURLとして同一なので受理する。
    assert!(is_supported(&format!(
        "https://link.expo2025-wallet.com:443/pay?to={CHECKSUM_ADDR}&master_currency_id=487"
    )));
}

#[test]
fn path_other_than_pay_is_rejected() {
    for prefix in [
        "https://link.expo2025-wallet.com",
        "https://link.expo2025-wallet.com/",
        "https://link.expo2025-wallet.com/pay/",
        "https://link.expo2025-wallet.com/PAY",
        "https://link.expo2025-wallet.com/pay/../other",
        "https://link.expo2025-wallet.com\\@evil.example/pay",
    ] {
        assert_invalid_url(prefix, "path must be /pay");
    }
}

#[test]
fn completely_unparseable_string_is_invalid_url() {
    assert!(matches!(
        parse("not a url"),
        Err(ParseError::InvalidUrl { .. })
    ));
}

#[test]
fn missing_to_param() {
    let link = url("master_currency_id=487&amount=0x1");
    assert_eq!(parse(&link), Err(ParseError::MissingParam { name: "to" }));
}

#[test]
fn missing_master_currency_id_param() {
    let link = url(&format!("to={CHECKSUM_ADDR}&amount=0x1"));
    assert_eq!(
        parse(&link),
        Err(ParseError::MissingParam {
            name: "master_currency_id"
        })
    );
}

#[test]
fn unsupported_numeric_currency_id() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=1&amount=0x1"
    ));
    assert_eq!(
        parse(&link),
        Err(ParseError::UnsupportedCurrency {
            id: "1".to_string()
        })
    );
}

#[test]
fn non_numeric_currency_id() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=abc&amount=0x1"
    ));
    assert_eq!(
        parse(&link),
        Err(ParseError::UnsupportedCurrency {
            id: "abc".to_string()
        })
    );
}

#[test]
fn malformed_address_wrong_length() {
    // 40桁ではなく39桁の16進文字列。
    let link =
        url("to=0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAe&master_currency_id=487&amount=0x1");
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAddress { .. })
    ));
}

#[test]
fn address_without_0x_prefix_is_accepted() {
    // `Address::from_str` は `0x` プレフィックスなしの40桁16進文字列も
    // 受け付ける。`parse_address` は意図的にこれを許容する。
    let link = url("to=5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed&master_currency_id=487&amount=0x1");
    let parsed = parse(&link).expect("should parse");
    assert_eq!(parsed.to.to_string(), CHECKSUM_ADDR);
}

#[test]
fn malformed_address_invalid_hex_char() {
    let link =
        url("to=0xgaAeb6053F3E94C9b9A09f33669435E7Ef1BeAed&master_currency_id=487&amount=0x1");
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAddress { .. })
    ));
}

#[test]
fn non_hex_amount() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=zzzz"
    ));
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAmount { .. })
    ));
}

#[test]
fn empty_amount() {
    // `amount=` のようにパラメータ自体は存在するが値が空の場合は、
    // パラメータ省略（`None`）とは区別してエラーとする。
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount="
    ));
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAmount { .. })
    ));
}

#[test]
fn bare_0x_prefix_amount_is_rejected() {
    // `amount=0x` のようにプレフィックスのみで16進数字が続かない場合も
    // エラーとする。ruintの `from_str_radix` は空文字列を `Ok(0)` として
    // 受理してしまうため、金額0への静かな化けを防ぐ回帰テスト。
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x"
    ));
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAmount { .. })
    ));
}

#[test]
fn underscore_in_amount_is_rejected_not_skipped() {
    // 回帰テスト: ruintの `from_str_radix` は `_` を桁区切りとして読み飛ばす
    // ため、事前の16進数字チェックがないと `amount=_` が空文字チェックを
    // すり抜けて金額0になり、`0x1_000` も4096として黙って受理される。
    for amount in ["_", "0x_", "__", "0x1_000", "1_0"] {
        let link = url(&format!(
            "to={CHECKSUM_ADDR}&master_currency_id=487&amount={amount}"
        ));
        assert!(
            matches!(parse(&link), Err(ParseError::InvalidAmount { .. })),
            "amount={amount} should be rejected"
        );
    }
}

#[test]
fn amount_larger_than_u128_is_decoded_correctly() {
    // 34桁の16進数（128ビット超）。u128::MAXを大きく超えるが切り捨てられ
    // てはならない。
    let hex = "ffffffffffffffffffffffffffffffff00";
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount={hex}"
    ));
    let parsed = parse(&link).expect("should parse");

    let expected = U256::from_str_radix(hex, 16).unwrap();
    assert_eq!(parsed.amount, Some(expected));
    assert!(parsed.amount.unwrap() > U256::from(u128::MAX));
}

#[test]
fn amount_larger_than_u256_is_rejected_not_panicking() {
    // 65桁の16進数 => 260ビットで、U256の256ビット容量を超える。
    let hex = "f".repeat(65);
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount={hex}"
    ));
    assert!(matches!(
        parse(&link),
        Err(ParseError::InvalidAmount { .. })
    ));
}

#[test]
fn address_amount_pair_matches_parsed_link_fields() {
    let link = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    ));
    let parsed = parse(&link).expect("should parse");
    let pair = parsed.address_amount();
    assert_eq!(pair.address, parsed.to);
    assert_eq!(pair.amount, parsed.amount);
    assert_eq!(parsed.address(), parsed.to);
    assert_eq!(parsed.amount(), parsed.amount);
}

#[test]
fn validate_checksum_accepts_correctly_checksummed_address() {
    assert!(validate_checksum(CHECKSUM_ADDR).is_ok());
}

#[test]
fn validate_checksum_rejects_single_flipped_case_char() {
    // アドレス中の最初の16進文字の大文字小文字を反転させる。
    let tampered = CHECKSUM_ADDR.replacen('a', "A", 1);
    assert!(validate_checksum(&tampered).is_err());
}

#[test]
fn validate_checksum_rejects_all_lowercase() {
    // alloy-primitivesの `parse_checksummed` は入力がチェックサム表記と
    // 一字一句一致することを要求する。大文字小文字を統一した文字列は
    // チェックサム情報を持たないため、曖昧でないとして許容するのではなく
    // 拒否される。
    let lower = CHECKSUM_ADDR.to_lowercase();
    assert!(validate_checksum(&lower).is_err());
}

#[test]
fn is_supported_matches_parse_ok() {
    let ok = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=487&amount=0x{ONE_TOKEN_HEX}"
    ));
    let bad_host = "https://evil.example.com/pay";
    let bad_currency = url(&format!(
        "to={CHECKSUM_ADDR}&master_currency_id=1&amount=0x1"
    ));

    assert!(is_supported(&ok));
    assert!(!is_supported(bad_host));
    assert!(!is_supported(&bad_currency));
}
